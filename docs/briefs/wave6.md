# Briefs: wave 6 (engine streams that close the ledger)

Each section is one stream. The rules of `README.md`, section "Rules for every stream", apply. The integration branch is `dev-next`: `git merge dev-next` before each slice report. Build directory: the one in the start message. Set `KICAD_CLI=D:/KiCad/bin/kicad-cli.exe` on every command that runs the engine or `kicad-cli`.

## sch-scene-2

Owned: `crates/render/src/sch/`. Sources: `eeschema/sch_painter.cpp`, `eeschema/sch_view.cpp`. Work: the canvas items that sch-scene left out (`docs/progress/sch-scene.md`, "Remains", and the 11 rows of `docs/parity.md` for this stream): hatch fills, net highlight, operating-point values, hop-overs (take the geometry from plot-2 after its merge; do not port it twice), the DNP cross and the other attribute marks, net-name tokens, intersheet references, selection shadows and brightening at KiCad's sizes, the low contrast at fit zoom that the app-wire snapshots show (check line widths against KiCad's minimum pen in pixels). Gate: the schematic image compare of `docs/progress/sch-scene.md` against `kicad-cli sch export svg` rendered to PNG on the demos, with the numbers before and after; `--snap` pictures of each new item, judged by eye. Model: Opus 5.5 high.

## text-vars

Owned: `crates/engine/src/text_eval/` (new or the existing module that `docs/progress/font.md` and `plot-2.md` name for `expand_text_vars`), `xtask/src/text_vars.rs`. Sources: `common/text_eval/`, `common/string_utils.cpp` (`ExpandTextVars`, `GetTextVars`), `eeschema/sch_reference_list.cpp`, `eeschema/sch_symbol.cpp`, `sch_sheet.cpp`, `sch_field.cpp`, `sch_label.cpp` (`ResolveTextVar` of each), `pcbnew/board.cpp`, `footprint.cpp`, `pcb_text.cpp` (`ResolveTextVar`), `common/project.cpp` text variables, `common/title_block.cpp`. Work: every `${...}` variable of every item kind with cross-references (`${REF:FIELD}`), pin functions, the `@{...}` expressions with non-numeric results, the nesting and recursion limits, the unresolved markers that ERC and DRC report. Gate: port `qa/tests/common/test_text_eval*.cpp` and the text variable tests of `qa/tests/eeschema` and `pcbnew`; on the corpus, the shown text of every text item equals the text in `kicad-cli sch export svg` and `pcb export svg` output (count compared and different items). Model: Opus 5.5 high.

## variants

Owned: `crates/engine/src/sch/variants/`, `crates/engine/src/pcb/variants/` (or the files where the item fields live), commands in `crates/engine/src/core/variants.rs`. Sources: grep the KiCad tree for `VARIANT` (`eeschema/sch_symbol.cpp` variant fields, `schematic.cpp` variant list, `dialogs/dialog_*variant*`, `pcbnew/footprint.cpp` variants, the `--variant` option of the `kicad-cli` commands, the BOM and position exporters). Work: design variants as KiCad 10 stores and applies them: the list, per-symbol and per-footprint overrides (DNP, exclude from BOM, field values), the current variant, every exporter and check that takes a variant. Gate: each `kicad-cli` command with `--variant` against Kelvin on the corpus projects that have variants (list them; if none has, build three from corpus projects with scripted commands and compare with KiCad on the saved result). Model: Opus 5.5 high.

## generators

Needs `router-board` on `dev-next`. Owned: `crates/engine/src/pcb/generators/` (new), commands in `crates/engine/src/core/generators.rs`. Sources: `pcbnew/generators/` (`pcb_tuning_pattern.cpp`, the generator tool), `pcbnew/pcb_generator.cpp`, `pcbnew/tools/generator_tool*.cpp`. Work: the generator item life cycle (create, edit, regenerate all, remove, properties) and tuning patterns (single, differential pair, skew) on the meander placers of `router-tuning`. Gate: every board of the corpus with a `generated` item regenerates to the same tracks as the file holds (count equal and different); QA tests ported. Model: Opus 5.5 xhigh.

## cleanup

Starts when no board engine stream runs (it touches shared types). Owned: the duplicated types that `docs/handoff.md` lists under "cleanup", across `crates/engine`. Work: one type per concept, callers updated, no behaviour change. Gate: every gate of `AGENTS.md` and every `xtask` compare that a progress file names gives the same numbers before and after; record both. Model: Opus 5.5 xhigh.

## kicad-10-router-logs

Owned: `xtask/src/route_logs.rs`, `docs/progress/router-logs.md`. Work: the router QA of KiCad replays event logs (`qa/tools/pns/`, `qa/data/pns/`). Port the log player (`pns_log_file.cpp`, `pns_log_player.cpp`) on the ported router, and replay every log of the corpus. Gate: the count of logs whose result equals the expected commit in the log; list the others with the first differing item. Model: Opus 5.5 high.
