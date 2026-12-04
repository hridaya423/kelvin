# v0.2 lane `diff`: visual diff and review

Branch `lane/diff`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/diff`. Builds run on the Windows PC:
`~/kelvin-build/pc-sh diff '<cmd>'`.

## Done, with evidence

- Engine diff, reports and review pins compile. `~/kelvin-build/pc-sh diff 'cargo te -q diff::'`:
  `test result: ok. 11 passed; 0 failed; ... 2839 filtered out`.
- `kelvin` builds with `kelvin pcb diff` and `kelvin sch diff`.
  `kelvin pcb diff RoyalBlue54L-Feather.kicad_pcb` on an untouched copy of the corpus board: "No differences
  between the two versions."

## In work

- The strip renderer reuses one headless device (a device per crop cost 1.3 s on the PC).
- App compare view `crates/app/src/vcs/compare/`: first compile.

## Remaining

- Proof on the corpus board with real edits: strips in both themes judged by eye, summary read, timing.
- Schematic strip proof.
- App snapshots in both themes; version switch time on jetson (under 30 ms).
- Harsh pass: huge board, inner layer, moved and rotated part, deleted net, no changes, both themes.

## Decisions

- Items match by UUID. A footprint or symbol that was deleted and placed again with the same reference is one
  "changed" item, noted "re-created". Wires and tracks re-created with identical geometry are not reported.
- Nets compare by name on boards. Schematic nets compare by their pin sets; a renamed automatic net
  (`Net-(...)`) with the same pins is not a change.
- Review pins live in `<project>.kelvin-review.json`. The file is removed when the last pin is removed. KiCad
  does not read it and no KiCad file changes.
- Agents reach the diff and the pins through the engine registry (`vcs.*`), so the MCP server exposes them
  without a change in `crates/cli`.
- The compare view takes over the window and is read-only: editing keys and actions do nothing while it is
  open. Dialogs (quit, save) still show over it.
- The compare view reads the saved files for "Working copy" and says so when the document has unsaved edits.
