# Progress: the frame of an edit (stream `speed-edit-frame`, item A16)

Branch `speed/edit-frame` (from `dev` `7cd54d7f1`), worktree `t3-9c152157-f785e71b6ae5a33d`. Build directory `C:/kelvin-build/target-speed-ui` (profile `perf` only), scratch `C:/kelvin-build/tmp-speed-ui`. Board: jetson-agx-thor-baseboard, a fresh copy for each run.

Programs: "before" is a `perf` build of `7cd54d7f1` (`C:/kelvin-build/tmp-speed-ui/a16-before/kelvin-app.exe`, and `board_mem.exe` beside it). "After" is a `perf` build of `de2c7a973` (`C:/kelvin-build/tmp-speed-ui/a16-after/kelvin-app.exe`).

## Tools

- A13's `tools/actions.py` (the action script) and A12's `tools/snaps.py`, `tools/kprobe.py`. `snaps.py` reads `click/b/click--selection-.json`; this item deleted that folder with the old run output and wrote the file again with the same 15 clicks as `xtask/src/bench_app.rs` (`gesture_script`, `Action::Click`).
- `tools/a16-cargo.sh <cargo args>`: every cargo command of this item. It stops (exit 99) when drive C has under 21 GB free, and prints the free space and the count of `cargo`/`rustc` processes.
- `tools/a16-compare.py <adapters> [files]`: the Save frame of each `actions.py` run (frames from 13.15 s to 13.8 s, headless waits taken out), and with `files` the end-state pixel difference and a byte comparison of every saved file of the two kept board folders.
- `crates/engine/examples/board_mem.rs` has two new modes: `board_mem clone <board>` times the copy of the whole board and of each large part, and three edits on a shared board (move of U21, a track width, the delete of U21); `board_mem undo <project> [edits]` opens the project in the engine and reports the live heap after the open and after the edits (item.move of U21).
- Temporary timers (never committed): `kprobe` lines around `apply_batch`, undo and redo, `refresh`, `prepare_board_rebuild`, `Document::from_engine`, `set_selection`, `Arc::make_mut` in `Design::pcb_mut` and `recalculate_ratsnest`.

## What the timers found (RTX, jetson)

`board_mem clone` on jetson (quiet batch, 4 compiler processes beside it): whole board 35 ms; footprints (1,125) 28 to 29 ms; tracks (25,386) 2 ms; zones (125) 2 to 2.4 ms; board drawings 0.2 ms; zone triangulations 0.2 ms; one footprint (U21) 0.04 ms. The footprints are 80 % of the copy.

## What changed

1. **Each footprint is shared** (`84c458932`). `Board.footprints` is `Vec<Shared<Footprint>>`. `Shared<T>` (`crates/engine/src/pcb/shared.rs`) is an `Arc<T>` with `Deref`, and `DerefMut` through `Arc::make_mut`, so a write copies one footprint, and only when another board revision holds it. Items stay plain structs with public fields. A board revision copy (`Arc::make_mut` of `Design.board`) now copies a vector of 1,125 pointers in place of 1,125 footprints. The undo history keeps `BoardItem::Footprint(Footprint)`, a deep copy, as before.
2. **The explicit Save writes the schematic on the thread** (`de2c7a973`). `Engine::save_board_later` now hands out `LaterWrites`: the board (its `Arc`) and each modified schematic sheet (a copy of its `Screen` with its `SaveContext`), in the order of the modified set, with their paths in the written list at their old places. `LaterWrites::write` formats and writes them with the same `write_replacing`. The app's save thread runs it; a failed write marks the documents of the write unsaved again (it marked only the board before).
3. **The document refresh** (`de2c7a973`). `Document::from_engine` read four JSON queries on every edit (summary, layers, nets, components; the components answer of jetson is 980 KB). It now reads the project name, the folder, the dirty state and the component list from the design directly; layers and nets stay queries. The `Document` is the same value.
4. **The rebuild thread starts after the frame's document work** (`de2c7a973`). `rebuild_board` is split into `prepare_board_rebuild` (carry, repaint, hide, the job) and `start_board_rebuild` (the thread and the lookup build); `refresh_parts` starts the thread at its end, so the document refresh and the selection run before the rebuild and lookup threads compete with the frame.

## Route and changed sites

Route (a), sharing inside the board model, at the item level for footprints only. Route (b) does not work: the shown `Pcb`, the rebuild and connectivity threads and the engine's lookup caches hold the old revision while the next edit writes.

The footprint change touched 92 files (387 lines added, 192 removed, together with the save and refresh changes): about 130 sites, nearly all of one of five kinds: `.push(footprint)` to `.push(footprint.into())`; `Option<&Shared<Footprint>>` to `Option<&Footprint>` (`.map(|footprint| &**footprint)` or `&*board.footprints[i]`); `BoardItem::Footprint(x.clone())` to `Footprint::clone(x)`; `.map(BoardRef::Footprint)` to a closure; `remove`/`mem::replace` to `.into_inner()`. One line in `crates/render/src/library.rs` (A14's area) changed: `.map(|(footprint, _)| footprint.into())`. Nothing in `crates/engine/src/pcb/parser*` changed.

Changed public types:

- `kelvin_engine::pcb::board::Board::footprints`: `Vec<Footprint>` to `Vec<Shared<Footprint>>`.
- New `kelvin_engine::pcb::shared::Shared<T>`.
- `kelvin_engine::pcb::component_class::ComponentClassSettings::all_assignments`: takes `&[Shared<Footprint>]`.
- `kelvin_engine::core::BoardWrite` replaced by `kelvin_engine::core::LaterWrites` (`documents()`, `write() -> Result<(), SaveError>`); `Engine::save_board_later` returns it.

## Numbers (jetson, 2026-11-30, `a16-before` against `a16-after`, back to back)

Frame CPU in ms, from `actions.py` with `SAVE=1`. "Action" is the worst frame of the action. Compiler processes of other agents beside each run: RTX before 5, after 5; UHD 770 before 6, after 4. A first pair without the Save (RTX 4, UHD 770 6 beside) gave the same picture: before 130 to 518 (RTX), 156 to 610 (UHD 770).

| Action | RTX before | RTX after | UHD 770 before | UHD 770 after |
| --- | ---: | ---: | ---: | ---: |
| drop of U21 (move) | 155 | 81 | 174 | 91 |
| rotate | 244 | 115 | 235 | 128 |
| flip | 240 | 129 | 255 | 148 |
| undo | 281 | 119 | 385 | 137 |
| redo (palette) | 363 | 134 | 242 | 149 |
| lock (property change) | 381 | 156 | 319 | 133 |
| unlock (property change) | 314 | 126 | 322 | 109 |
| delete of U21 | 350 | 111 | 306 | 90 |
| undo of the delete | 507 | 202 | 195 | 82 |
| delete of a track segment | 177 | 67 | 123 | 70 |
| explicit Save (Ctrl+S, 21 files written) | 504 | 104 | 497 | 103 |

The install frame (the frame after the rebuild thread ends, `Renderer::sync` of the new scene) is out of this item's scope and did not change: RTX 144 to 241 before, 148 to 246 after.

### The parts of the action frame (RTX, temporary timers)

| Part | before (A13's timers on `dev`) | after (`de2c7a973` plus timers, 2 compilers beside) |
| --- | --- | --- |
| `Arc::make_mut` of the board (the copy of the old revision) | 89 to 179 (615 on the undo of the delete) | 10 to 29 (p50 12) |
| engine commit `apply_batch` (with the copy and `recalculate_ratsnest`) | 100 to 180 | 35 to 59 (p50 51) |
| `recalculate_ratsnest` inside the commit | not split out | 20 to 40 (p50 30) |
| undo or redo in the engine | in the 100 to 180 above | 56 to 76 |
| `refresh` (all of it) | 75 to 93 | 17 to 49 (p50 30) |
| `Document::from_engine` | 31 to 60 (44 to 109 in this item's first timer run) | 8 to 14 (p50 10) |
| `set_selection` | 15 to 20 | 10 to 12 |
| `prepare_board_rebuild` (carry and repaint) | 5 to 12 | 4 to 24 (p50 10) |
| explicit Save, frame part | 364 to 434 | 83 to 104 (the board and sheet writes, 2.3 s, on the thread) |

The timers explain about 80 ms of a 115 ms action frame; the rest (view build, commit and paint of the frame) has no timer.

### Batch side (`board_mem`)

"Before" is a `board_mem` built from the engine source of `7cd54d7f1` with the same example file; the runs alternate before and after; 7 to 11 compiler processes ran beside them.

| Measurement | jetson before | jetson after | vme-wren before | vme-wren after |
| --- | ---: | ---: | ---: | ---: |
| parse, median of 5, in s (pairs) | 0.941, 0.874 | 0.883, 0.852 | 0.533, 0.505, 0.465, 0.507, 0.561 | 0.534, 0.683, 0.474, 0.469, 0.503 |
| heap peak during the parse | 197.9 MB | 197.3 MB | 194.8 MB | 194.9 MB |
| model after the parse | 114.0 MB | 114.0 MB | 125.8 MB | 125.9 MB |
| allocations of the parse | 1,482,577 | 1,483,702 (+1,125: one `Arc` per footprint) | 2,223,114 | 2,224,622 (+1,508) |
| connectivity build, heap peak over the model | 178.4 and 198.9 MB | 202.2 and 178.4 MB | 318.8 and 274.9 MB | 328.3 and 280.3 MB |

Mean parse time of the vme-wren pairs: 0.514 s before, 0.533 s after; without the one pair at 0.683 s (9 compiler processes beside it), 0.511 s against 0.482 s. The connectivity peak moves by up to 25 MB between two runs of the same program (thread timing), in both programs. No rise over 3 %.

### Undo history (`board_mem undo`, jetson, 20 moves of U21)

Before: undo depth 20, live heap 238.3 MB after the open, 252.4 MB after the 20 edits, a rise of 14.1 MB. After: the same numbers (238.3, 252.4, 14.1 MB). The history keeps the same deep copies.

## Proof of identical results (at `de2c7a973`)

- Snapshots (`snaps.py`, RTX, jetson, `a16-before` against `a16-after`): 0 different pixels in each of the 8 pairs (board, selection, menu, drag, dropped, edit-click, click-menu, click-end). Files `C:/kelvin-build/tmp-speed-ui/snaps/a16-before/*.png` and `.../a16-after/*.png`. Opened and judged `edit-click.png`: R351 selected with its properties, the ratsnest of the moved U21, the status "Edited".
- End state of the whole action run with Ctrl+S (`work-actions/end-a16-before.png` against `end-a16-after.png`): 0 different pixels.
- Saved files after that run: 24 files compared byte for byte; all equal except the known line of `power.kicad_sch` (line 11329, the uuid of a table that the loader makes at random). The saved board differs from the source board, so the edits are in it.
- Engine, all test programs of `cargo test --profile perf -p kelvin-engine` (run directly, with the environment of `.cargo/config.toml`): library 2,805 pass, 0 fail, 16 ignored; the 12 integration test programs 100 pass, 0 fail. Among them `save_board_later_tests` (pic_programmer: a footprint move, the upgraded sheets written on the later path, the same files byte for byte and the same written list as `save`).
- App (`kelvin-app --bin kelvin-app`, filters `move snap select pick click drag save autosave history props group board stage inspector undo connect ratsnest kiway vcs footprint component net`): 806 pass, 1 fail, 7 ignored. The failure is the known `select_actions_tests::a_dropped_svg_opens_the_import_form_of_the_editor_with_the_file_filled_in` (`C:/kelvin-build/tmp-shell` does not exist).
- `perf` xtask (built from `de2c7a973`), run directly with the environment of `.cargo/config.toml`: `comments` 0 forbidden in 0 files; `pcb-roundtrip` 602 identical (3 of them up to KiCad's heap-address order), 47 identical to the `kicad-cli` re-save only, 3 rejected by both, 0 different, 0 errors; `drc-compare` 301 boards equal, 0 different, 6 without an oracle, 0 errors.
- `cargo check --profile perf --workspace --all-targets`: passes (after the last code commit).

## Still over the bar, with the measured cause

- **The action frame of an edit: 67 to 202 ms (RTX), 70 to 149 ms (UHD 770).** Parts: the engine commit 35 to 59 ms, of which `recalculate_ratsnest` 20 to 40 ms (the port of KiCad's incremental ratsnest, `pcb/connectivity/mod.rs`; KiCad does the same work in `BOARD_COMMIT::Push`) and the remaining board copy 10 to 29 ms; `refresh` 17 to 49 ms (`Document::from_engine` 8 to 14, `set_selection` 10 to 12, the carry and repaint 4 to 24); about 35 ms of the frame without a timer.
- **The remaining board copy, 10 to 29 ms**: tracks (25,386, 2 ms in a quiet batch), zones with their fills (125, 2 to 2.4 ms), board drawings and the zone triangulation cache (0.2 ms each) are still copied whole on each edit. The next step: `tracks: Shared<Vec<BoardTrack>>` (one shared vector, so that the batch loops keep their contiguous memory) and `zones: Vec<Shared<Zone>>` (a refill copies one zone). Started and reverted in this item: drive C stayed under the 21 GB floor from 06:00 to 06:43, and a cold build on drive D and a second whole proof did not fit the time.
- **Undo and redo, 56 to 76 ms in the engine**, the undo of a delete the most: the same copy and ratsnest work as the commit.
- **The explicit Save frame, 83 to 104 ms**: the copy of the 20 sheets (`Screen::clone`) with their save contexts, the project file and the local settings, on the frame. Not split further.
- **The install frame, 144 to 246 ms**: `Renderer::sync` (A14, `crates/render`).

## Decisions

- Tracks, zones and drawings stay plain vectors in this pass: their copy is 2 to 5 ms in a quiet batch, against 29 ms for the footprints, and each would touch another 100 or so sites.
- The temporary timers were never committed; the "after" programs have none.
- Drive C was under 21 GB from about 06:00 to 06:43. No cargo command started in that time; the build did not move to drive D, because no build of this item was due before the space came back.
- The undo history keeps deep copies (`BoardItem` is unchanged), so its memory cannot rise.
- `Document::from_engine` builds the components from the design and not from the `components` query; the query stays for the API.
