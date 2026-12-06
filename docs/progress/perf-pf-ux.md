# Lane pf-ux: the frame never waits, nothing fails in silence, the keyboard never sticks, the look has a floor (campaign of 2026-12-06)

Scope: `crates/app/src/shell/saving.rs`, `autosave.rs`, `shell/history.rs`, `inspector.rs`, `find_bar.rs`, `workspace/tab_strip.rs`, `hud.rs`, `library_load.rs`, `keymap/`, `tools/zone_settings.rs`, `palette/`, `theme/`, `icons.rs`. Not mine: `shell/pcb*`, `stage.rs`, `open.rs`, `tools/board.rs`, `tools/route/`, `sheets.rs`, `crates/render`. A one-line edit outside the list is named in the table below.

Machine: the PC (`pc-sh pf-ux`, build directory on drive D, loaded by about ten other cargo processes while this lane ran, so every time below is indicative and every claim rests on counts or on a test that reads a state).

## Findings

| # | Lead | Verdict | What was done | Evidence | Commit |
| --- | --- | --- | --- | --- | --- |
| 1 | `save`: file writes on the frame | open | | | |
| 2 | `autosave.rs`: `interval_seconds()` reads the settings from disk on the frame | confirmed | settings are read once at open (on the open thread) and refreshed every 30 s beside the frame | | |
| 3 | `autosave_tick`: the schematic text is rendered on the frame | confirmed | the screen is rendered on the autosave thread | | |
| 4 | `check_autosave` runs git processes on the frame when a project is opened | confirmed | the crash search runs on a thread; the answer is taken on a later frame | | |
| 5 | `history.rs` is synchronous | open | | | |
| 6 | Find Next scans the board every time | confirmed | the hit list is kept for (text, options, revision, board) | | |
| 7 | `library_load.rs` thread start without fallback | confirmed | `run_on_thread_or_here` | | |
| 8 | A save that fails part of the way names no written file | confirmed | the save thread reports the files it wrote; `save_all` reports the libraries it wrote | | |
| 9 | Footprint edits missing from the unsaved-changes check | confirmed | `library_unsaved` and the status word count library footprints | | |
| 10 | An autosave failure shows nothing | confirmed | one toast per run of failures | | |
| 11 | Opening a project creates `.history` at once | refuted as a Kelvin fault: KiCad 10.0.8 does the same (`common/eda_base_frame.cpp:986`, `Kiway().LocalHistory().Init( Prj().GetProjectPath() )` when the frame is made and on each settings change) | none | porting rule | |
| 12 | "Save As" answers "Saved a copy" | refuted: in a project KiCad's own code makes Save As a copy (`eeschema/files-io.cpp:1166`, `saveCopy = aSaveAs && !Kiface().IsSingle()`); the toast names the file | none | | |
| 13 | `undo_changes` applies a hotkey twice | reproduces, but is KiCad's: `widget_hotkey_list.cpp:408-409` calls `changeHotkey( ..., GetHotKey(), false )` and `changeHotkey( ..., GetHotKey(), true )`; a fix changes the hotkey file that Kelvin writes | none; proposal below | | |
| 14 | The zone tool opens the modal properties at the first corner | reproduces, KiCad's: `pcbnew/tools/zone_create_helper.cpp:127-139` (`createNewZone` shows the dialog and a cancel ends the zone) | none; proposal below | | |
| 15 | Nets are not listed in the palette from the schematic before the board is drawn; a net forces the board view | confirmed | nets list when the document has them; in the schematic a net is highlighted on the sheet | | |
| 16 | Tab cycles inside the inspector | confirmed | `travel` returns false at the first and last row and the key goes on | | |
| 17 | Panel hide buttons have no name | confirmed | `.label` on eight panels | | |

## Proposals that need the orchestrator

- `undo_changes` (13): KiCad sets the alternate key to the primary key. If the orchestrator wants Kelvin to keep the alternate binding, it is a deviation of `docs/deviations.md` (the hotkey file differs from KiCad's in that one case).
- Zone properties (14): draw the outline first and open the properties at the closing corner, or edit them in the inspector. KiCad asks first; the design bar says inline before modal. A product call.

## For another lane

- (filled in as found)
