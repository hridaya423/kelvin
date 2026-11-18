# Lane `shell`

Brief: `docs/briefs/lane-shell.md`. Branch `t3/shell-lane-implementation`. Build directory `C:/kelvin-build/target-shell`, release profile only. Snapshots: `D:/kelvin/snaps/<scope>/`.

## State

Round 0 (step 0): the seven stream branches are merged. The first build of the merged tree is in progress.

| Scope | Branch | Head merged | WIP commit |
| --- | --- | --- | --- |
| app-wire | `t3/kelvin-app-wire` | `39f8e58` | progress file only (slice 2 attach run, timing notes): kept |
| ui-palette | `t3/ui-palette-implementation` | `f95aec6` | none |
| app-tools | `t3/implement-app-tools` | `e44a252` | none |
| ui-inspector | `t3/ui-inspector-slice` | `1896f94` | progress file only: kept |
| ui-layers | `t3/ui-layer-visibility` | `03e22ba` | `layers_panel/colors.rs` (layer colour edit, slice 1b) and the progress file: see below |
| setup-panels | `t3/implement-setup-panels` | `1e63ede` | engine `custom_rules.set`, `custom_rules.check`, `layers.set` and their commit model; app pages `setup/layers.rs`, `setup/rules.rs`: see below |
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

## Next three steps

1. Build the merged tree, fix the errors of the merges and of the two WIP commits.
2. Tests: `cargo test --release -j 4 --no-fail-fast -p kelvin-app -p kelvin-engine -p kelvin-cli`.
3. A snapshot of every scene of the merged shell, judged by eye; then the "lane base" report.
