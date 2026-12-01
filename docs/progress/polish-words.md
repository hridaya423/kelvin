# Polish wave 2: words and messages (agent PB)

Branch `polish/words`, from `dev` at `4ccbf04fc`. Brief: `docs/polish/ranked.md` wave 2. Build directory `D:/kelvin/build/target-speed-ui` (profile `perf`), scratch `C:/kelvin-build/tmp-polish-words`. The baseline binary of the start commit is `C:/kelvin-build/tmp-polish-words/kelvin-app-base.exe` (built from a detached worktree `C:/kelvin-build/tmp-polish-words/base`).

## Items

| # | Item | State | What changed | Test |
| --- | --- | --- | --- | --- |
| 1 | Engine errors in user words (F4, F17, F35) | code done | `crates/app/src/shell/words.rs`: one mapping from `CommandError` to a sentence (reference names, no UUID, no command name, "Kelvin cannot do this yet" for "not ported"); used at `State::engine_applied` (the one place where an engine refusal becomes UI text), palette form failures, route steps, clipboard, checks, and the string errors of other dialogs (`refusal_words`). Raw error goes to the log line `kelvin: <command> refused: <raw>`. Form titles show no engine id; engine forms carry the tag "Engine command". | `words::tests::*` |
| 2 | Rotate of a footprint text works (F4) | code done | Engine `crates/engine/src/core/pcb_footprint_children.rs`: `board_item.rotate`, `board_item.flip` and `item.delete` take a footprint field, a footprint text, or a pad, as KiCad's EDIT_TOOL does (field turns about its own position, delete hides a field, a pad stands for its footprint unless free pads are allowed). | `pcb_tests::rotate_flip_and_delete_take_a_footprint_field_inside_its_footprint_as_kicad_does` |
| 3 | False error at route start (F5) | code done | X ran `route.start`, then the immediate-action prime ran it again and the engine refused. `route::prime` now returns when a route is in progress. | picture |
| 4 | Palette ranking (F2, F39, F28) | code done | Engine commands rank below every human command (score minus 10,000), their meta is "Engine command", binding metas show no command id, inert menu entries are not listed in `/` search, engine form descriptions use the form's length unit. | `palette_rank_tests::*` (30 queries) |
| 5 | Format strings (F13) | checked, no code change | Only two `%s` reach a screen: the Produce PCB scene (a KiCad base dialog that neither KiCad 10 nor Kelvin opens in a real flow) and the CADSTAR import warning "Design rule %s was not found", which KiCad prints the same way (porting rule keeps it). | |
| 5b | New-project form (F18) | code done | Placeholder "Name, for example my-board"; Create is disabled until name and folder are set; the line under the form names only what is missing; no second error. | `control_tests::the_new_project_form_names_only_what_is_missing_and_creates_nothing_until_it_is_complete` |
| 6 | Errors that name the thing (F16, F19, F20, F43) | code done | Save failure: "<file> was not saved: <cause>. Save it to another folder with Save As…" with a Save As… button on the toast (new toast action). PCM: "The repository no longer offers version X of <name>. Press Refresh, then pick a version from the list." Library table: "Row N: …" and the empty nickname cell says "Nickname required". Python console: one sentence and the fix, traceback under Details. | `words::tests::a_save_failure_*`, `console::tests::a_console_that_does_not_start_*`, `dialog_tests` library rows |
| 7 | No-ops (F8, F38) | code done | Annotate records only symbols that change (`modify_changed`); a bulk command with an empty diff says "Nothing changed: the design was already up to date." Opening a library footprint uses `Engine::apply_without_undo` (no History entry, no Undo that closes it). | pending: picture + roundtrip |
| 8 | One name for one thing (F34, F44, F48, F70, F66) | code done | `docs/polish/glossary.md`. Output folder everywhere; tab tooltips name the PCB Editor and Schematic Editor; hotkey Restore Defaults has a scope tooltip; plot and print layer lists show the board's layer names; US spelling in UI strings (colour, centre, behaviour, neighbour); real ellipsis in palette, menus, context menus, clarify menu; "Already Placed", "Recently Used" without dashes; Net Inspector unescapes net names; 3D loading stages and the GPU preference note without renderer or environment names. | |

## Found beyond the items (not fixed)

- M on a selected footprint text moves the whole footprint (`Host::top` in `crates/app/src/shell/tools/board.rs` promotes children for the move tool). KiCad moves the text alone. The move tool's preview and `item.move` both need the change; it is in the move tool's area.
- The schematic canvas cannot select a symbol field alone: `crates/render/src/sch/symbols.rs` draws the fields under the symbol's id. KiCad selects a field alone and R turns it (SCH_FIELD::Rotate). In Kelvin R on a clicked field turns the whole symbol, which is consistent with what is selected, so no refusal reaches the user; the engine's `item.rotate` still answers `InsideItem` for a field id (agents). Selection of fields is a canvas feature beyond this wave.
- Engine forms reached with `>` still prefill raw UUIDs in their `ids` field; a reference-aware id field is a form feature.
- History shows "Edit Properties" (KiCad's undo text, stored in the command log) next to sentence-case engine titles.

## Proof

Pending: build, tests, pictures, snaps.
