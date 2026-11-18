# Lane `shell`

Brief: `docs/briefs/lane-shell.md`. Branch `t3/shell-lane-implementation`. Build directory `C:/kelvin-build/target-shell`, release profile only. Snapshots: `D:/kelvin/snaps/<scope>/`. Scripts: `D:/kelvin/shell/` (`snap.sh`, `strip.sh`, `gate_move.py`, `scripts/*.json`); private project copies: `D:/kelvin/shell/projects/`.

## State

Round 1. Step 0 is done: the lane base is merged with `dev-next` (merge `e873db59`). App-wire slice 2 is done (ERC markers on the schematic, `report_sheets`), and the ui-palette check states are done. The scope in work is app-tools slice 1: the board click path on jetson is rebuilt (hit index over chunks, boxes per handle, a uuid index in `Pcb`), and its gates remain.

| Scope | Branch | Head merged | WIP commit |
| --- | --- | --- | --- |
| app-wire | `t3/kelvin-app-wire` | `39f8e58` | progress file only (slice 2 attach run, timing notes): kept |
| ui-palette | `t3/ui-palette-implementation` | `f95aec6` | none |
| app-tools | `t3/implement-app-tools` | `e44a252` | none |
| ui-inspector | `t3/ui-inspector-slice` | `1896f94` | progress file only: kept |
| ui-layers | `t3/ui-layer-visibility` | `03e22ba` | `layers_panel/colors.rs` (layer colour edit, slice 1b) and the progress file: the file stays in the tree without a `mod` line; slice 1b wires it in |
| setup-panels | `t3/implement-setup-panels` | `1e63ede` | engine `custom_rules.set`, `custom_rules.check`, `board_layers.set` and their commit model: finished and tested; app pages `setup/layers.rs`, `setup/rules.rs`: in the tree without a `mod` line, slice 2 wires them in |
| project-manager | `t3/project-manager-start-screen` | `f80b633` | none |

## Merge decisions

- Right click on the canvas: Rune keeps one secondary-press handler per element, so the palette's context menu replaced the selection tool's handler. Now `tools::secondary` selects the item under the pointer (an empty selection only, as `PCB_SELECTION_TOOL::Main` does) and then opens `palette::menu::open` at the window point. The menu opens only while no interactive tool is active; an active tool keeps its own right-click behaviour.
- `shell/stage.rs`: the old click and box selection (`select_at`, `select_box`) are gone; selection is the tools' (`tools::select`).
- The inspector keeps app-wire's one-pass flex layout of the right column (the list shrinks to three rows, no height reads that feed back) and ui-inspector's `virtual_rows` list with editable rows.
- Board flip (ui-layers) rebuilds the scene; the ratsnest and the DRC marker layers (app-wire) are added again, and the markers mirror with the board as the ratsnest does.
- Keys: the canvas tools, the shell keymap, and the palette take no key while the setup dialog or a project-manager prompt is open.
- `icons::NEW` (project-manager) and `icons::ADD` (setup-panels) had the same glyph; `ADD` stays.
- `State::switch_project` keeps the palette session (recent commands) across projects, as it keeps the keymap.
- `Action::RunDrc` has the palette's disabled reasons: "Open a project first." and "The project has no board."
- Merge of `dev-next` (the schematic lane base): the commit model keeps both sides. `Picker` has the setup arms (`Project`, `BoardSettings`, `Rules`) and dev-next's arms (`SchVariants`, `BoardVariants`, `Library`); `Commit::finish` gives the pickers, the edited project file, the rules text and the staged library files. `Engine::apply` writes the rules file first and the design-block files second; a failure of either puts the design and the project file back. A save of the project file writes the schematic variant list too, as KiCad writes every project parameter on each save.

## Lane base results

- Tests after the `dev-next` merge: 1,258 passed, 1 failed (the setup no-change gate, fixed). On `4ef9af15`: 1,259 passed, 1 failed (the menu bar check test, fixed in the same commit). App and render tests on the app-tools head: 36 and 2 passed.
- Snapshots of every scene of the merged shell (before the `dev-next` merge, judged by eye, no merge fault): 72 files in `D:/kelvin/snaps/shell-base/`. Pre-existing notes: the setup dialog's scrim hides the board; under a flipped board the tools' scene coordinates are mirrored, which app-tools checks for the move tool.

## Next three steps

1. app-tools slice 1: judge the click frames on jetson, the move gate (`gate_move.py`, needs a release `kelvin-cli`), the tool strips (`scripts/tool_*.json`), the full app and render tests, then the slice report.
2. Merge `dev-next`, run the tests, and send the reports of app-wire slice 2, the ui-palette state, and app-tools slice 1.
3. ui-inspector slice 2 (the panel rules, field tables, stack rows, keyboard, undo), then ui-layers slice 1b (`layers_panel/colors.rs`).
