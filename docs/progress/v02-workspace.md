# v0.2 lane `workspace`

Branch `lane/workspace` from `v02`. Scope: multi-project tabs, split view with live schematic-to-board sync, inline BOM, cross-project circuit paste (spec section 4.3 and Phase 4).

## The user's task (design bar, step 2)

- **Tabs.** A hardware engineer who works on a product of several boards (mainboard, carrier, sensor board) switches between them tens of times a day: to check a connector pinout against the mating board, to copy a power stage. The shortest path: every project stays open in one window; one click or `⌘⇧]` switches with no reload; the tab shows which project has unsaved work; closing asks only when work would be lost.
- **Split view.** While placing and routing, the engineer reads the schematic next to the board many times an hour. The shortest path: both editors side by side (`⌘⇧\`), selection in one highlights and frames the other (KiCad's cross-probing), the divider drags, `⌘⌥\` gives the focused side the whole window and back.
- **Live sync.** After a schematic edit the engineer otherwise opens Update PCB, runs it and reads a report. Kelvin runs KiCad's dry run in the background after the edits settle and shows a quiet badge on the board ("Schematic changed · 2 updates for the board"); the list says what changes; one press applies it as one undo step. Nothing changes on the board without that press; the classic dialog stays one press away (Options…).
- **BOM.** Before ordering, and while picking parts, the engineer wants the grouped part list with stock and price. `⌥B` opens a drawer with KiCad's "Grouped By Value and Footprint" rows; a click selects the parts on both canvases. Stock and price come only from the parts cache on disk; a part without data says so.

## Done (evidence below each)

(filled in as slices land)

## In work

## Remaining

## Decisions

- A tab is a whole parked `State` (the shell already replaced the whole `State` on a project change). `workspace::hand_app_to` moves the app-wide fields (theme, keymap, palette, settings in `ui`, agents, manager except the project's files and locks, waker, toasts) to the incoming tab; everything else stays with its project: engine, undo history, autosave timer, canvases and scenes, selection, view. `switch_project` now uses the same function, which also fixes a fault: before, opening a project from the project manager reset `ui.common`, `ui.eeschema`, `ui.pcbnew` and the theme to their defaults.
- Instant switching keeps the GPU upload of each parked tab: the canvas compositor parks a renderer whose scene belongs to a parked tab (`kept_scenes`) and takes it back when that scene shows again; parked renderers of closed tabs are dropped.
- Opening a project while one is open adds a tab (KiCad replaces the project). Opening a project that is already open shows its tab.
- Memory per tab is the growth of the process footprint (macOS `ri_phys_footprint`, Linux RSS, Windows working set) from the start of the open until the board scene, connectivity and rebuilds settle. It is shown in the tab's tooltip.
- The sync badge runs `board.update_from_schematic` with `dry_run` through `Engine::preview_batch_output`, which changes nothing and adds no undo step; the apply runs the same command with KiCad's default options (no deletion of extra footprints), so the board result is exactly KiCad's Update PCB result.
- The BOM uses the engine's port of KiCad's fields table (`symbol.fields_table`, preset "Grouped By Value and Footprint"). Stock and price are read from the `parts` lane's cache files (`<cache>/data/<LCSC>.json`, the same reply format) with a small reader in the app, because `lane/parts` is not merged into `v02` yet; once it is, the reader can call `kelvin_engine::parts::jlc` instead. No network access.
- Circuit paste is a new Kelvin command beside the port (`circuit.copy`, `circuit.paste`): the schematic part is KiCad's paste (unique references); footprints keep their own geometry and library ids and get the paths of the new symbols; then KiCad's Update PCB assigns references, fields and nets; tracks and vias take the nets their pads now have. The paste is refused while the target board waits for other schematic updates, so it never applies unrelated changes.
