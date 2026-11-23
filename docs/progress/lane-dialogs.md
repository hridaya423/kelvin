# Lane dialogs

## For the orchestrator

- 2026-11-23 step 0: hook test gave result B ("no such file"; the hook file was copied just before the test, so it may load only after a restart). I type no path of a KiCad program in a shell.
- Orders of 2026-11-23 19:55 taken: build directory `C:/kelvin-build/target-dialogs` from the next cargo command; work until 05:00 on 2026-11-24; commit at least every 30 minutes; after 05:00 answer a sweep with "stopped by the user's order of 2026-11-23 until the user says go".
- Rows `Data collection` and `Footprint wizard log` close by existing rulings (no Sentry build; native wizards): note-only closures, listed here for the orchestrator.

## Done (committed cb82c0e01, app builds, tests not yet run)

- Preferences pages added at the end of `PAGES` (so the scene and test indices stay valid): Footprint Editor > Footprint Defaults; Drawing Sheet Editor > Grids; Drawing Sheet Editor > Colors; Common > Hotkeys; Program > Advanced Configuration. `FP_DEFAULTS` split into Graphics Defaults and Footprint Defaults.
- Hotkeys editor hosted in Preferences (`Preferences.hotkeys`); OK writes `user.hotkeys` (`save_hotkeys`). List title is "Hotkey List".
- Advanced Configuration page: 89 entries (`crates/engine/src/project/advanced_entries.rs`), filter, edit, reset, writes `kicad_advanced`.
- Library table dialog titles: Symbol / Footprint / Design Block Libraries.

## Open rows and the next step

1. Run `cargo test -p kelvin-app dialogs_extra`, `menu_reach`, and the engine test `project::advanced_entries`; fix failures.
2. Add scenes for the Hotkeys page and the Advanced Configuration page; write `--snap` PNGs to `D:/kelvin/snaps/dialogs`, judge them, close the ledger rows in `docs/parity/11-dialogs.md` with a `verified by control list: ` note.
3. Footprint chooser: "Recently Used" group and "No footprint selected" status (`shell/chooser.rs`).
4. Items list dialog (new), wired into Board Setup > Layers removal.
5. Drawing Sheet Editor > Toolbars page.
6. Verification-only rows: GAL options panel, Base display options panel, DS Display options, Edit library tables, Notebook base panel.

## Decisions

- New Preferences pages go at the end of `PAGES`.
- Advanced Configuration page always shows (not only under Maintenance).
- Advanced Configuration save is a faithful port: reset-to-default is not persisted.
