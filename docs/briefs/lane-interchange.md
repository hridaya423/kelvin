# Lane `interchange`: importers, the IPC API, version control

Read `lanes.md` first; its rules apply. Build directory: `C:/kelvin-build/target-interchange`. Lane index: `docs/progress/lane-interchange.md`.

Design bar: `docs/design-bar.md` applies to the version control UI (rule 13 of `lanes.md`).

## Step 0: merge order

| Scope | Branch | Head on 2026-11-18 |
| --- | --- | --- |
| import-eagle | `t3/import-eagle` | `ffd692b` |
| import-misc | `t3/import-misc-formats` | `f3bac97` |
| import-altium | `t3/import-altium-pcb` | `b4eba65` (WIP commit last, 7 files) |
| import-easyeda | `t3/import-easyeda` | `bab1734` (WIP commit last; adds `import/easyedapro/`) |
| import-cadstar-pads | `t3/import-cadstar-pads` | `2cc3a19` |
| ipc-api | `t3/implement-ipc-api` | `ef839a8` |
| vcs | `t3/vcs-git-worktree-tests` | `8fd2fdb` (WIP commit last, 1 file) |

The shared importer parts are on `dev`: `crates/engine/src/import/mod.rs`, `import/common/pcbnew_jobs_handler.rs` (one row of `PLUGINS` per format), and the gate `cargo xtask import-compare <format>` (`xtask/src/import_compare.rs`: saved board with uuids masked, JSON report, stdout, stderr, exit code, `.kicad_dru`). Where a branch has its own copy of one of them, keep the one on `dev` and move the format into it.

## Scopes, in order

Each importer scope has its section in `wave5.md`. The gate of each is `import-compare` on every file of that format in the corpus, then the schematic and library side against `kicad-cli sch upgrade`, `sym upgrade` and `fp upgrade` output, then the project import (board and schematic together) as an engine command.

1. **import-eagle**. Progress `docs/progress/import-eagle.md`. Boards: 4 of 4 equal, on `dev`. Next: `.lbr` footprint libraries with the `fp upgrade` conversion path (commit `ea06094` was not built), the Eagle schematic and symbol library import, the `bus_entry_needed` ERC row, the project import.
2. **import-misc** (KiCad legacy, P-CAD, Fabmaster, Allegro, gEDA, LTspice and the others of its section). 17 commits not merged: its first slice report with the legacy board gate numbers is due.
3. **import-altium**. The binary records, the PCB compound file and the module root were in work; nothing was built at the stop.
4. **import-easyeda** (Std and Pro).
5. **import-cadstar-pads**. The CADSTAR board loader passed `cargo check`; no gate has run.
6. **ipc-api**. Brief `wave5.md`, section `ipc-api`. The crate `kelvin-api` with the KiCad API schema, prost code generation, the NNG request and reply transport, and the board item serializers was in work.
7. **vcs**. Brief `wave5.md`, section `vcs`, progress `docs/progress/vcs.md`. On `dev`: the git commands, remotes, local history, 54 tests. Remaining, none deferred: `kigit_pcb_merge` and the schematic merge driver on the board and schematic models; the autosave saver registry and `EnforceSizeLimit`; KiCad's secret store on the Windows Credential Manager, only if a crate that is already in `Cargo.lock` gives the API; the UI under `crates/app/src/vcs/` (commit dialog, branch and remote dialogs, history pane, status marks) with one function for the project tree of lane `shell`; a gate `cargo xtask vcs` against real `git` output.

## Scope move of 2026-11-23 02:03

The scope `design-blocks` (7 open rows, weight 20) is yours, from lane schematic.

## Scope move of 2026-11-23 05:55

To lane board (`board-extra`): Tuning Pattern Properties. To lane schematic (`sch-extra`): the ERC of `electric.sch`.

## Scope move of 2026-11-23 07:30

The stream `ix-extra` is yours (9 open rows): six IPC API commands (`InjectDrcError`, `InteractiveMoveItems`, `RunAction`, `FlipItems`, `HitTest`, `SaveSelectionToString`; from lane schematic), the IPC API route of Python scripting (`kicad-python` against the API server, the plugin manager), the plugin runner of the IPC route and Refresh Plugins (from lane plugins). The Rust side of the API (`crates/api`, `xtask/src/kipy*`, `xtask/src/api.rs`) is yours again for these rows; the `pcbnew` package stays with lane plugins.

## Scope move of 2026-11-23 16:58

Work order of the relay, 2026-11-23 16:50 and 16:54 (the user: "ok hmu as soon as its 100"; "i want to make sure 100% means like fully 100% is done"). 100 % means: every row is `done`; no row has an `unverified: ` note (its full gate ran on the whole corpus and passed, or its interactive test ran); the row list is complete against KiCad's own lists. Order of work in a lane: feature rows, then the set-aside rows (speed rows, database drivers, the 5 zone fills as an exact port, the Board painter layer), then the `unverified: ` list. The one exception: a Space mouse row closes with `unverified: no 3Dconnexion device`. No route round the session boundary (rule 31). Yours: the two database driver rows, then the list check of the file format plugins and the IPC API.

## Scope move of 2026-11-23 18:34

Yours (stream `ix-extra`), from the list check of the dialog classes by lane views: Restore Project from Local History; Git commit; Git switch branch; Generate Database Connection; Preferences page Common > Version Control. Each is a port of the KiCad dialog and closes verified by its control list (the relay's ruling of 17:02): control list, choices and defaults compared with the source, a judged snapshot, a test that opens it, changes the fields, applies and checks the written file.

## Scope move of 2026-11-23 19:56

To lane board (it had no row): the four open rows Legacy schematic writer, Legacy symbol library writer, 3D model loader X3D, gEDA footprint library delete (stream `board-extra` now), and the whole stream `dialogs-pcb` (its `unverified: ` rows). Do not work on them. Yours stay: `vcs`, `import-*`, `design-blocks`, `ix-extra`.
