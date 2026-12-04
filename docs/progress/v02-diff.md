# v0.2 lane `diff`: visual diff and review

Branch `lane/diff`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/diff`. Builds run on the Windows PC:
`~/kelvin-build/pc-sh diff '<cmd>'`.

## Done

Nothing is verified yet.

## In work

- Engine: item-level diff of boards and schematics in `crates/engine/src/vcs/diff/`, version resolution
  (working tree, revisions, files), text, Markdown and JSON reports. Review pins in `vcs/review.rs`.
  Queries `vcs.compare`, `vcs.review`; commands `vcs.pin_add`, `vcs.pin_resolve`, `vcs.pin_remove` in
  `core/compare.rs`. First compile pending.

## Remaining

- Engine tests (moved and rotated part, deleted net, inner-layer change, no change, schematic connectivity).
- `kelvin pcb diff` and `kelvin sch diff`: PNG strip and text summary.
- Canvas overlay in `crates/render`, compare view and review mode in `crates/app`, snapshots in both themes.
- Proof on a corpus board with real edits; switch time; harsh pass.

## Decisions

- Items match by UUID. A footprint or symbol that was deleted and placed again with the same reference is one
  "changed" item, noted "re-created". Wires and tracks re-created with identical geometry are not reported.
- Nets compare by name on boards. Schematic nets compare by their pin sets; a renamed automatic net
  (`Net-(...)`) with the same pins is not a change.
- Review pins live in `<project>.kelvin-review.json`. The file is removed when the last pin is removed. KiCad
  does not read it and no KiCad file changes.
- Agents reach the diff and the pins through the engine registry (`vcs.*`), so the MCP server exposes them
  without a change in `crates/cli`.
