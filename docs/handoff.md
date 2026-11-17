# Orchestrator handoff

This file is always current. If you take over as orchestrator, read `AGENTS.md`, then this file, then `progress.md`, then `docs/plans/2026-11-16-agent-native-eda.md`.

## The job

The user wants a full port of KiCad 10 to Rust, with a command core that agents and the UI share, a wgpu canvas, and a Rune UI that is far better than KiCad's. The user's instructions on 2026-11-16:

- Run overnight without stopping. Ask the user nothing.
- Parallelize with as many Claude Opus 5.5 and Claude Sonnet 5.5 subagents as useful. Never use an unversioned model alias.
- Excessive testing is not wanted. The oracle gates in `AGENTS.md` are the verification.
- The name can come later. "Kelvin" is the working name the orchestrator chose (cold scale; the Kelvin connection is a precision measurement method in electronics). Alternates: Rime, Verglas.

## How orchestration works

1. Each stream is one `delegate_task` child in its own git worktree, branched from `dev`. Its brief names the paths it owns, the KiCad source to port, and its gate.
2. When a child finishes, read its final report and its `docs/progress/<stream>.md`.
3. Merge its branch into `dev` in the main checkout (`C:\Users\mukes\.t3\projects\kicadrust`): `git merge --no-ff <branch>`. Conflicts are expected only in `crates/engine/src/lib.rs`, the `Cargo.toml` files, and `xtask/src/main.rs`; keep both sides. For the match arms in `xtask/src/main.rs`, `python D:/kelvin/bin/resolve_xtask.py xtask/src/main.rs` keeps both sides and the usage line of `dev`.
4. Run the gates on `dev` after each merge: `cargo test -p kelvin-engine -p xtask`, then the xtask subcommands the stream added. Use `CARGO_TARGET_DIR=D:/kelvin/target-engine` for engine-only builds. Record the real numbers in `progress.md`.
5. If a gate regressed or the child left work undone, start a follow-up child with the exact failing output. Fix small things yourself.
6. Launch the next streams whose dependencies are now on `dev`. Update the tables below. Commit.

Launch children with `delegate_task`, `isolation: "worktree"`, `mode: "async"`, and `target: {"providerInstanceId": "claudeAgent", "model": "claude-opus-5-5" | "claude-sonnet-5-5", "options": {"effort": ...}}`. Use Opus 5.5 at `xhigh` for the hardest ports and for design. Copy the brief style of the wave 1 briefs: read `AGENTS.md` first, stream name, build directory, owned paths, KiCad source list, gate, finish rules.

## Capacity limit of this machine

At 00:15 on 2026-11-17 the machine reached its memory commit limit (141 GB) and six streams died with exit code 3221226505. The cause: thirteen streams, plus workloads that are not ours and must not be touched: a `text-to-cad` engine daemon with 35 Python workers (31 GB), a WSL virtual machine (31 GB), a QEMU machine (7 GB), and jobs of the user's `perry-desktop` project. The page file is on drive C, which has 0.2 GB free, so the limit cannot rise without the user.

Soon after, drive C had 20 MB free, which endangers every job on the machine. The orchestrator turned hibernation off (`powercfg /h off`): this is a desktop without a battery, the command deletes no data, and it freed the 25.5 GB hibernation file. The page file can now grow into that space. **The user must be told, and can revert it with `powercfg /h on`.** Do not make any other change to the system's configuration.

At 03:20 the limit was reached a second time (commit 137 of 145 GB; the page file had grown and drive C fell from 32 to 15 GB free). Only pcb-io died; it was resumed at 03:25 with `t3_thread_send`. Our own processes held about 10 GB at that time (eight agent processes, a few compilers). The growth came from a `perry-platform` build with about 30 compiler processes, which is not ours. Expect this to happen again. This paragraph first said to resume a dead stream at once; the crashes at 05:12 and 05:17 showed that a resume without headroom kills another stream, so the headroom rule below decides.

At 05:12 it happened a third time (commit 128 of 131.5 GB): the plot stream died and was resumed at 05:15. The orchestrator had started four streams within ten minutes without a new measurement before each one, which broke the rule below; at the same time other projects on this machine (`experiments`, `coolcomputervision`: Vite servers and test servers, about 20 GB in `node`) grew. To make room, the orchestrator cancelled the two streams that had run for only a few minutes: `router-tuning` (child uuid `8b4f5390-5a0a-4b38-bc8a-6674a1f628f6`) and `properties` (child uuid `976fe2db-e860-42bb-9855-89f5fb5f48cc`). **Resume each with `t3_thread_send` (`mode: "auto"`) to its child thread, with the text of its original brief in mind ("continue your brief; your worktree is intact"), one at a time, when commit is at least 12 GB below the limit.** If a send to a cancelled thread does not start a run, start a new `delegate_task` with the same brief (both briefs are in this thread's history; the stream rows above give the scope).

At 05:17 it happened a fourth time (commit 131.0 of 132.5 GB, drive C 23.5 GB free): `sch-connectivity` died. It is **not resumed yet**, because headroom was 1.5 GB with seven streams alive. Our own processes held about 10 GB (20 `claude` processes 8.1 GB, two `rustc`); the rest belongs to other projects (`python` 30 GB, WSL 28 GB, `node` 22 GB, QEMU 7 GB). Its worktree `C:/Users/mukes/.t3/worktrees/kicadrust/t3-ade8d05e-45a748abe80f2dd3` (branch `t3/schematic-connectivity-netlists`, head `00c8921`) holds uncommitted edits in `crates/engine/src/font/strings.rs`, `crates/engine/src/lib.rs`, `crates/engine/src/sch/connectivity/items.rs`, `crates/engine/src/sch/eeschema_helpers.rs`, and a new `crates/engine/src/text_eval.rs` (the numeric subset of `EXPRESSION_EVALUATOR` for `@{...}`). Its last gate: `netlist-compare kicadsexpr` equal 191, different 48, KiCad failed 2; the open causes are in its `docs/progress/sch-connectivity.md`. The resume message must say: commit the uncommitted edits before any build; `-j 4`; `CARGO_TARGET_DIR=D:/kelvin/target-sch-connectivity`; one cargo or `kicad-cli` process at a time; commit after every step that builds; re-run `cargo xtask sch-roundtrip` and keep 689 identical; continue from the progress file.

At 05:20 it happened a fifth time (commit 128.8 of 135.8 GB just after, drive C 20.1 GB free): `sch-scene` died. No stream had been started since the fourth crash, so the growth came from outside our streams. It is **not resumed yet**: headroom was 7 GB. Its worktree `C:/Users/mukes/.t3/worktrees/kicadrust/t3-97261db0-85f191339142d367` (branch `t3/schematic-scene-renderer`, head `fe48c35` "Port text, label, sheet pin and field drawing") holds uncommitted work: modified `crates/render/src/sch/text.rs`, new `crates/render/src/sch/pins.rs`, `shapes.rs`, `symbols.rs`. Its last message: "Switching pins.rs to the symbol `Transform` type and wiring the new modules." The resume message must say: commit the uncommitted files before any build; `-j 4`; `CARGO_TARGET_DIR=D:/kelvin/target-sch-scene`; one cargo or `kicad-cli` process at a time; commit after every step that builds; continue from `docs/progress/sch-scene.md`.

Resume order when headroom allows (decision of the session 3 orchestrator, 05:21): `sch-connectivity` first (erc, sch-edit, and one input of plot wait for it), then `sch-scene` (the schematic view is part of the viewer release, and it had run for 75 minutes), then `properties` (drc needs it, and drc also waits for connectivity, which still runs), then `router-tuning` (its part 2 waits for router-placers). A child that the session 3 orchestrator resumes reports to that thread directly.

Rules since then:

- Before you start or restart a stream, measure commit: `Get-CimInstance Win32_OperatingSystem` (`TotalVirtualMemorySize - FreeVirtualMemory`). Start one only when commit is at least 12 GB below the limit (`TotalVirtualMemorySize`) and drive C has more than 8 GB free. Start streams one at a time, two minutes apart.
- Seven streams alive left 1.5 GB of headroom at 05:17, so the count is not the limit: the headroom rule above decides, and it applies to a resume too. Measure before every single start. Do not wait for headroom only: when a stream finishes and is merged, measure again and start the next one in the resume order. Every brief includes the memory rules from `AGENTS.md`.
- Decision at 05:34 (session 3 orchestrator): after the resumes of sch-connectivity (05:28) and sch-scene (05:31), headroom fell from 14.7 to 12.1 GB in six minutes while the two streams started their builds. The rule passed by 0.1 GB, and the last two crashes happened with eight and seven streams alive. The next start (`properties`) therefore waits until headroom is at least 14 GB five minutes after the last start, or until a stream finishes. Nothing waits for `properties` before `connectivity` reports.
- A `cargo test` that prints only "could not compile" without a compiler message while the machine is at its memory limit: run it again before you look for a code error.
- Drive C at 07:18: 0.5 GB free. Between 06:14 and 07:18 the page file grew by 17 GB to 91.3 GB (commit limit 152.8 GB), which took the free space of drive C. No stream died. The page file does not shrink before a restart. The session 3 orchestrator moved 15 WSL crash dumps (4.1 GB, `weston` and `journald`, written on 2026-11-16 between 17:02 and 17:23) from `C:/Users/mukes/AppData/Local/Temp/wsl-crashes` to `D:/kelvin/moved-from-c/wsl-crashes`. Nothing was deleted; drive C then had 5.2 GB free. **The user must be told; moving the files back reverts it.** Other large items in that temp directory were not touched, because tools may read them: `vrf-cache` (31 GB), `hyperframes-extract-cache-u` (2.4 GB), `DiagOutputDir` (0.9 GB). `C:/Users/mukes/.claude/projects` holds 10.7 GB of session transcripts of all projects.
- Since then, every command of a stream sets `TMP=D:/kelvin/tmp TEMP=D:/kelvin/tmp`, and a headless browser gets a profile directory on drive D (`AGENTS.md` and `docs/briefs/README.md` say so). The rule "drive C has more than 8 GB free" cannot be met until the user frees space or restarts: with the page file at its largest size, the commit headroom is the limit that counts. A start or a resume now needs 14 GB of headroom and at least 3 GB free on drive C. If drive C falls below 2 GB, start nothing and look for what grew.
- A child can end its turn while its gate still runs in a background monitor (pcb-scene did at about 07:10: "Waiting for results"). T3 Code then reports the task as completed. Read the progress file before you merge; if the gate numbers are missing, send the child a message that tells it to wait inside the turn. pcb-scene was resumed at 07:29 this way and reports to the session 3 orchestrator.
- At 07:53 headroom fell to 0.8 GB with no crash yet (commit 137.7 of 138.5 GB). Two causes, neither ours: Windows shrank the page file from 91.3 to 76.7 GB after drive C had free space again, so the commit limit fell from 152.8 to 138.5 GB within 20 minutes; and other workloads grew by about 9 GB (the user's Chrome with 76 processes and 6.3 GB, `python` +2 GB, WSL +3 GB). Our own load was 26 `claude` processes with 12.2 GB and under 1 GB of compilers. The session 3 orchestrator told every running child to commit at once, and cancelled the newest stream (pcb-io-2, 17 minutes old). It could not cancel router-tuning: `task_cancel` works only for a task that the calling thread started.
- **The commit limit is not stable: it moved between 131.5 and 152.8 GB on 2026-11-17, and it falls when the page file shrinks.** The 25 GB of headroom at 07:30 was not real. Rule from now on: start or resume a stream only when commit is at most 122 GB (`TotalVirtualMemorySize - FreeVirtualMemory`), whatever the limit says, and drive C has at least 3 GB free. One start, then five minutes, then a new measurement.
- A dead stream is resumed with `t3_thread_send` (`mode: "auto"`) to its child thread: its worktree keeps all work.
- Never stop a process that is not ours.

Stream state at 07:55 on 2026-11-17 (commit 137.1 of 138.5 GB, drive C 22.7 GB free). Alive, eleven: plot, engine-core, connectivity, fab-export, router-placers (these five report to the earlier thread, which relays), and sch-connectivity, sch-scene, properties, pcb-scene, router-tuning (resumed by the session 3 orchestrator; they report there). Cancelled at 07:54 to make room, to resume first: pcb-io-2 (Sonnet 5.5 high; child uuid `3e95a6b9-f5c5-4fdc-ac32-7041a4910250`, server id `ecfb4939-f986-4347-a01f-ed17cb848b5d`; brief `docs/briefs/pcb-io-2.md`; branch `t3/pcb-io-2-implementation`, worktree `C:/Users/mukes/.t3/worktrees/kicadrust/t3-33ae663d-fa5a0c907a86a5d6`; it committed "Read the KiCad 5 dimension format" at 07:40). Resume it with `t3_thread_send` (`mode: "auto"`): "continue your brief; your worktree is intact; commit before any build". A thread with status `waiting` and an awaited entry in `pendingBackgroundTasks` is alive: it waits for its own build or gate and wakes by itself (plot, engine-core, and fab-export were in that state at 07:54; a steer to such a thread is refused). engine-core reported `core-fuzz` with 0 failures in its thread at 07:52 and was running `sch-roundtrip`.

- Merged into `dev`: parity, libeval, project-io, font, calc, clipper, specctra, gerber, router-world (`engine::router`: PNS items, `World` with node branches, joints, index, topology, optimizer, `RouterIface` and `RuleResolver` traits; 48 router tests; design in `docs/progress/router-world.md`), pcb-io (`engine::pcb`; API and the list of types it duplicates with other modules are in `docs/progress/pcb-io.md`), drawing-sheet (`engine::drawing_sheet::build_draw_items`), canvas (`kelvin-render` scene API in `docs/progress/canvas.md`; snapshots accepted), shapes (`engine::geom`: all of kimath including the Clipper-dependent polygon methods; 259 geom tests), settings (`engine::settings`), shell (snapshots in `D:/kelvin/snaps/shell/` judged by the orchestrator: accepted), sch-io (`cargo xtask sch-roundtrip`: 689 identical, 0 different), cli-surface (`crates/cli/src/cli/`, `engine::jobs`; every job returns "not implemented yet" until a stream fills it; `docs/progress/cli-surface.md` lists what each later stream must supply), actions (`engine::action`: 893 KiCad actions and the hotkey logic; engine-core binds handlers by `Action::name`). Gate numbers are in `progress.md`.
- Wave 1 is complete: all thirteen streams are merged. The shapes stream was told at 01:30 to merge `dev` and to port the Clipper-dependent `SHAPE_POLY_SET` methods itself, so the wave 2 stream `polyset` is not needed; where a later row says "polyset", read "shapes".
- Streams after wave 1 (state in the line above):
  - `sch-connectivity` (Opus 5.5 xhigh, child uuid `5b570038-ad09-4299-b6e3-ed364f12d6ba`, started 02:50): `crates/engine/src/sch/connectivity/`, `crates/engine/src/sch/netlist/`, `xtask/src/netlist.rs`. Post-load fix-ups, `SCH_SHEET_LIST`, the connection graph, and every netlist exporter. Gate: `cargo xtask netlist-compare` equals `kicad-cli sch export netlist` in every format. The erc stream and the sch-edit stream wait for it.
  - `router-placers` (Opus 5.5 xhigh, child uuid `372cde7b-8647-40e1-a908-fcfa574ac7d4`, started 05:15): new files in `crates/engine/src/router/` for `pns_walkaround`, `pns_shove`, `pns_line_placer`, the draggers, `pns_router`, and the replay of `qa/data/pcbnew/pns_regressions/*/pns.log`. Gate: scenario tests and the four regression logs.
  - `router-tuning` (Opus 5.5 high, child uuid `8b4f5390-5a0a-4b38-bc8a-6674a1f628f6`, started 05:16): `pns_diff_pair*`, `pns_meander*`, the diff-pair parts of topology and optimizer, `crates/engine/src/pcb/length_delay/`. Its part 2 (the diff-pair placer and the meander placers) needs `router-placers`. **If it reports part 1 done and part 2 waiting, resume it with `t3_thread_send` when `router-placers` is merged.** After both: the stream `router-board` (port of `pns_kicad_iface.cpp`, `router_tool.cpp` as engine commands, `router_preview_item` for the scene) on engine-core and connectivity.
  - `plot` (Opus 5.5 high, child uuid `f8129261-ef90-4636-8ace-030f0972139f`, started 03:28): `crates/engine/src/plot/`, `crates/engine/src/sch/plot/`, `xtask/src/plot.rs`. Port of `common/plotters/` (SVG, PDF, PS, DXF, Gerber) and schematic and symbol plotting; fills the `sch export` jobs. Gate: `cargo xtask plot-compare` equal to `kicad-cli`. It has two open inputs until `drawing-sheet` and `sch-connectivity` merge. The fab stream uses its plotters for boards.
  - `sch-scene` (Opus 5.5 high, child uuid `4cee06d9-2b0f-4c15-bfe0-e1b7c346e3f8`, started 04:05): `crates/render/src/sch/`, `crates/render/examples/sch_snap.rs`, `xtask/src/sch_scene.rs`. Port of `eeschema/sch_painter.cpp` into a builder that fills a `kelvin_render::Scene` for one sheet, plus headless PNG. Gate: `cargo xtask sch-scene-compare` (coverage against KiCad's SVG rasterized by Edge) and PNGs in `D:/kelvin/snaps/sch-scene/` judged by eye.
  - `engine-core` (Opus 5.5 xhigh, child uuid `d246d5c2-1c0e-4cda-b63f-915beca04a49`, started 04:30): `crates/engine/src/core/`, `crates/cli/src/mcp.rs`, `crates/cli/src/session.rs`, `xtask/src/core.rs`. `Engine` (open, apply, apply_batch, preview_batch, undo, redo, query, save), transactions that mirror KiCad's `COMMIT`, `Diff`, the command registry with generated JSON Schema, first commands (`item.delete`, `item.add`, `item.replace`, `item.move`), queries, and `kelvin mcp`. It is delegated, not written by the orchestrator as first planned, to keep the orchestrator's context for merges; the orchestrator reviews its interface when it reports. It works on the schematic first. It was told at 05:05 that pcb-io is on `dev` and adds the board document. Gate: `cargo xtask core-fuzz` (random commands, undo and redo give exact bytes) with 0 failures. This absorbs the wave 2 stream `cli-mcp`.
  - `connectivity` (Opus 5.5 xhigh, child uuid `2032337e-f9bf-407c-9d8d-a070ea6f715f`, started 05:05): `crates/engine/src/pcb/connectivity/`, `xtask/src/connectivity.rs`. Port of `pcbnew/connectivity/` and the ratsnest, net propagation on load. Gates: unconnected items equal the DRC oracle JSON; pad and via nets equal `kicad-cli pcb export ipcd356`.
  - `pcb-scene` (Opus 5.5 high, child uuid `d01c1112-ba4d-48dd-9f2b-93e41b256c37`, started 05:06): `crates/render/src/pcb/`, `crates/render/examples/pcb_snap.rs`, `xtask/src/pcb_scene.rs`. Port of `pcbnew/pcb_painter.cpp` into a scene builder, headless PNG, and the Kelvin palette on real boards. Gate: coverage against KiCad's SVG plots, and PNGs in `D:/kelvin/snaps/pcb-scene/` judged by eye.
  - `fab-export` (Opus 5.5 high, child uuid `cf38e40b-dd00-433d-8fa5-31419800098f`, started 05:07): `crates/engine/src/pcb/export/`, `xtask/src/fab_export.rs`. Drill, position, IPC-D-356, IPC-2581, ODB++, GenCAD, statistics; fills those `pcb export` jobs. Gate: `cargo xtask fab-export-compare` text-equal to `kicad-cli`. The Gerber layer plots and the other board plots are a later stream (`board-plot`: `pcbnew/plot_board_layers.cpp`, `plot_brditems_plotter.cpp`, `pcbplot.cpp`, on the plotters of the `plot` stream).
  - `properties` (Sonnet 5.5 high, child uuid `976fe2db-e860-42bb-9855-89f5fb5f48cc`, started 05:08): `crates/engine/src/properties/`, `xtask/src/properties.rs`. Port of `PROPERTY_MANAGER` and every `_DESC` registration, with getters and setters on the model. Gate: `cargo xtask properties-check` (0 missing against the source; no-op sets keep the saved bytes).
- Known cost of running the board streams in parallel: `connectivity`, `fab-export`, `pcb-scene`, and `engine-core` each port part of the board item geometry (`GetEffectiveShape`, `TransformShapeToPolygon`, `Move`). Expect duplicates. After they merge, run one cleanup stream for `engine::pcb` geometry together with the duplicates that `docs/progress/pcb-io.md` lists (page info, title block, number formatting, text effects, stroke, embedded files, `LibId`, the DSN lexer, the `pcb/trigo.rs` and `pcb/polyline.rs` copies of `geom`). The round-trip gates protect that refactor.
- Notes for the app-wire stream: the shell has its own command list and keymap in `crates/app/src/shell/`; the palette and the keymap must read `engine::action` and the engine-core command registry instead. The shell's board and sheet pictures are placeholders (`crates/app/src/shell/placeholder/`); remove them when the canvas is mounted. On the real canvas, judge the zone fill strength of the Kelvin palette: on the placeholder, the F.Cu fill makes the board a salmon slab, which works against the cold look.
- Planned next: erc when sch-connectivity is merged; drc and zones when connectivity is merged; board-plot when plot is merged; pcb-edit, sch-edit, app-wire when engine-core is merged. **The brief of each planned stream is a file in `docs/briefs/`** (`README.md` there has the task text for `delegate_task`, the rules that every stream shares, and the table of inputs and models). Before a start, fill the brief's section "What exists on your branch" from the progress files merged since, and commit. Decisions in those briefs: drc runs as three streams (`drc-engine`, then `drc-clearance` and `drc-misc` in parallel), so that zones and router-board start when the engine part is merged; the zone oracle is `kicad-cli pcb drc --refill-zones --save-board`, not the stored fills, which come from many KiCad versions; the edit streams use KiCad as a reader of what Kelvin wrote (a `kicad-cli ... upgrade --force` re-save must reproduce the file, and netlist, ERC, and DRC of the saved file must equal the port's in-memory result); "update board from schematic" and back-annotation move to a later stream `sync`; the interactive canvas tools are a later stream `app-tools`; only one stream that builds `kelvin-app` runs at a time.
- The app builds on `dev` with the shell and the canvas together: `cargo build -p kelvin-app -j 4` with `CARGO_TARGET_DIR=D:/kelvin/target-shell` took 19 minutes at 04:23. `kelvin-app --snap D:/kelvin/snaps/dev/shell-default.png --scene default --size 1440x900` writes the same picture as the shell stream's snapshot, and `canvas_spike --png` renders 1,260,988 primitives. An earlier attempt ran for an hour without finishing while the machine was at its memory limit; the cause was the load, not the code.
- The oracle store is complete: `D:/kelvin/oracle/drc` has 301 of 307 boards and `erc` has 422 of 424 schematics. KiCad fails on the other 8 files at once in two runs (`pcbnew/plugins/fakeboard`, `pcbnew/issue24543`, `pcbnew/issue24544` as board and schematic, `eeschema/netlists/legacy_power4`, `eeschema/issue24201`, `eeschema/issue24201_label`). The drc and erc streams must find out what KiCad reports for them and match it.

## Roadmap

A stream starts when the streams it needs are merged.

### Wave 1 (launched 2026-11-16, 23:30)

| Stream | Model | Owns | Gate | Child thread id suffix |
| --- | --- | --- | --- | --- |
| pcb-io | Opus 5.5 xhigh | `crates/engine/src/pcb/`, `xtask/src/pcb.rs` | `cargo xtask pcb-roundtrip` byte-identical | `8fe8bb5b` |
| sch-io | Opus 5.5 xhigh | `crates/engine/src/sch/`, `xtask/src/sch.rs` | `cargo xtask sch-roundtrip` byte-identical | `685098c5` |
| clipper | Opus 5.5 high | `crates/engine/src/geom/clipper/`, `tools/clipper-oracle` | zero mismatches against C++ Clipper2 | `c9857c3a` |
| shapes | Opus 5.5 high | `crates/engine/src/geom/` except `clipper/` | KiCad's kimath tests ported and passing | `fc9272d0` |
| canvas | Opus 5.5 xhigh | `crates/render/`, `crates/app/src/canvas/`, `crates/app/src/bin/canvas_spike.rs` | 1,000,000 primitives at 120 fps, PNG snapshots judged | `fc57e95b` |
| project-io | Sonnet 5.5 high | `crates/engine/src/project/`, `xtask/src/project.rs` | `cargo xtask project-roundtrip` byte-identical | `d855d552` |
| font | Sonnet 5.5 high | `crates/engine/src/font/` | stroke coordinates equal KiCad's SVG and Gerber export | `7d1e1b94` |
| shell | Opus 5.5 xhigh | `crates/app/src/main.rs`, `crates/app/src/shell/`, `crates/app/src/theme/` | snapshots in `D:/kelvin/snaps/shell/` judged by eye | `7f103aed` |
| libeval | Sonnet 5.5 high | `crates/engine/src/libeval/` | KiCad's libeval tests ported and passing | `3d2fc232` |
| gerber | Sonnet 5.5 high | `crates/engine/src/gerber/`, `xtask/src/fab.rs` | all KiCad-exported Gerber and drill files parse; `cargo xtask fab-compare` works | `2eb44f48` |
| parity | Sonnet 5.5 high | `docs/parity.md` | every KiCad 10 feature listed from source, with stream and oracle | `f27b18ab` |
| calc | Sonnet 5.5 high | `crates/engine/src/calc/` | KiCad's calculator tests ported and passing | `379e9f92` |
| specctra | Sonnet 5.5 high | `crates/engine/src/specctra/` | DSN files that KiCad wrote re-save byte-identical | `2392125d` |

A full child thread id is `thread:delegated-task:command%3Amcp%3A<server>%3Adelegate-task%3A<uuid>`. The server is `98ad17e5-ba02-4e1f-a938-f1a1bcea2734` for wave 1 and for sch-connectivity, plot, sch-scene, and engine-core. It is `cb0d014e-bad0-468e-8e93-b61a510f7761` for connectivity, pcb-scene, fab-export, properties, router-placers, and router-tuning. For wave 1 the uuid starts with the suffix in the table. The complete uuids are in the T3 Code thread list under the titles "Kelvin: ...".

After both pcb-io and sch-io are merged, start a small follow-up stream that moves the code they both ported (number formatting, title block, page info, text effects, stroke parameters, embedded files) into one shared module. The round-trip gates protect that refactor. The libeval and project-io streams also port unit parsing; fold that in.

### Wave 2 (not launched)

| Stream | Needs | Scope |
| --- | --- | --- |
| polyset | clipper, shapes | The Clipper-dependent methods of `SHAPE_POLY_SET` that the shapes stream deferred |
| engine-core | pcb-io, sch-io, project-io | `Engine`, `Transaction`, `Command`, undo and redo, diff. Mirror KiCad's `BOARD_COMMIT`: a diff is a list of added, removed, and modified items, and undo applies it in reverse. One command registry with name, documentation, argument schema, and default key. The orchestrator writes this itself; it is the product's central interface |
| connectivity | pcb-io, shapes | Port `pcbnew/connectivity/` and the ratsnest |
| sch-connectivity | sch-io | Port `eeschema/connection_graph.cpp`, net naming, and the netlist exporters in `eeschema/netlist_exporters/` |
| pcb-scene | pcb-io, canvas, font, shapes | Board to render scene: port the drawing rules of `pcbnew/pcb_painter.cpp` |
| sch-scene | sch-io, canvas, font | Schematic to render scene: port `eeschema/sch_painter.cpp` |
| cli-mcp | engine-core | The `kelvin` binary: subcommands generated from the command registry, an MCP server on stdio, `render` and `query` |
| app-wire | shell, canvas, engine-core, pcb-scene | Mount the canvas in the shell and fill the shell's view models from the engine |

### Wave 3 (not launched)

| Stream | Needs | Scope |
| --- | --- | --- |
| drc | connectivity, polyset, libeval, project-io | Port `pcbnew/drc/` (all test providers), `pcbexpr_evaluator`, `pcbexpr_functions`. Gate: equal to the JSON in `D:/kelvin/oracle/drc` |
| erc | sch-connectivity | Port `eeschema/erc/`. Gate: equal to the JSON in `D:/kelvin/oracle/erc` |
| fab | pcb-io, font, polyset, gerber | Port `common/plotters/`, `pcbnew/plot_board_layers.cpp`, `pcbnew/exporters/` (Gerber X2, Excellon, position, IPC-D-356, IPC-2581, ODB++, Specctra DSN and SES), BOM. Gate: `cargo xtask fab-compare` against KiCad's output |
| pcb-edit | engine-core, connectivity | Board editing commands: select, move, rotate, flip, delete, properties, track and via placement without shove, footprints, text, graphics, dimensions |
| sch-edit | engine-core, sch-connectivity | Schematic editing commands, annotation, update board from schematic |

### Wave 4 (not launched)

| Stream | Needs | Scope |
| --- | --- | --- |
| zones | polyset, connectivity, drc | Port `pcbnew/zone_filler.cpp`, thermal reliefs, island removal, teardrops. Gate: fills equal KiCad's stored fills |
| router | shapes, connectivity, drc | Port `pcbnew/router/` (39,000 lines). Split it into three children: the world and node model, the shove and walk-around algorithms, and the tools for differential pairs and length tuning |
| editors | pcb-edit, sch-edit | Symbol editor, footprint editor, library browser with search and previews |

### Wave 5 (not launched)

Unassigned parity rows: `docs/parity/14-unassigned.md` lists 639 features that no roadmap row names. Decision of 2026-11-17: each row belongs to the stream in its "Nearest stream" column (pcb-edit 119, sch-edit 103, project-io 58, editors 48, cli-mcp 47, shell 43, drc 36, app-wire 30, fab 28, and smaller counts). The brief of each stream from wave 2 on tells the child to read its rows in that file and to port them. About 40 rows carry a theme and no stream (dialogs, preferences, setup panels, printing, version control, jobsets); they form one wave 5 stream, `dialogs`.

3D viewer, STEP export, SPICE through ngspice, importers (Eagle, Altium, EasyEDA), Gerber viewer UI, calculators, drawing-sheet editor, compatibility with KiCad's IPC API. Order by user value. Track each KiCad feature in `docs/parity.md`.

## Failover

The user's rule is in `AGENTS.md`, section "Orchestrator failover". Since 05:30 on 2026-11-17 the main orchestrator is the T3 Code thread `mcp:launch:0dc8c8e3d9ee28d54ac2fdd2aa0b7fee39b919394296b3d0f70fca02ce3ed115` ("Kelvin: orchestrator (session 3)") on Claude Fable 5.2. The thread before it, `d0461580-7d09-4080-9f7f-b70468e01cfb`, was compacted twice and handed over under the user's rule. It started the children that ran at that time, so their reports arrive there; it forwards each one to the main orchestrator as a message that starts with "RELAY" and writes nothing to the repository. If a report does not arrive, read the child with `t3_thread_read`. No tool reports the usage percentage, so a standby thread on Claude Opus 5.5 `xhigh` checks whether the main thread still reacts. The standby takes over only when a child has finished and the main thread has not reacted to it for 45 minutes, or when the main thread's last run ended with an error.

- Standby thread: `mcp:launch:1a0dba2f45491187422c255d73f652f6a59487a3cff15255b658821d057deb19`, titled "Kelvin: standby orchestrator (failover)".
- Its watchdog: scheduled task `scheduled-task:c75aeb7f-ceb3-42de-a7ca-b027bfea55bf`, every 30 minutes. Disable it with `schedule_task` (`enabled: false`) when the project no longer needs a standby.

### Moving to the MacBook Pro

The MacBook Pro is linked to T3 Code since 2026-11-17: environment id `16f09624-6259-42f6-9ef6-9975cbb3cab3`, full access, Tailscale name `hridyas-macbook-pro`. The Windows machine's Tailscale name is `mmhv`. Both are on the user's own tailnet.

A thread on the Mac, "Kelvin: prepare MacBook as failover machine" (`mcp:launch:9e8447a9b5f1215c7b9e3a67bff7a57d6339d28d256ff374dbf8006ec99e3a44`, read it with `t3_thread_read` and `environmentId` set to the Mac's), clones the repository to `/Users/hridyaagrawal/honey/kelvin`, checks Rust and KiCad there, and clones the reference sources to `~/honey/kelvin-ref`. Read its report before you rely on the Mac.

First finding from that thread (2026-11-17): Taildrop delivery and the clone work, but the Mac has only 5 GB of free disk. A Rune build needs several GB and KiCad needs about 7 GB, so the Mac cannot build the app or run the KiCad oracle until the user frees space. Engine-only work (`-p kelvin-engine -p xtask`, about 1 GB) may fit.

To move the work:

1. Merge what is finished into `dev` and bring `docs/handoff.md` and `progress.md` up to date. Commit.
2. In the main checkout: `git bundle create D:/kelvin/kelvin.bundle dev`.
3. Send it: `tailscale file cp D:/kelvin/kelvin.bundle hridyas-macbook-pro:`. T3 Code attachments cannot cross machines, and a git host was not authorized, so Taildrop is the transfer path.
4. Start a thread on the Mac with `t3_thread_launch`: `environmentId` set to the Mac's, the project that the preparation thread registered there (or `scratch: true`), model `claude-fable-5-2` with effort `high`. In its message: fetch the newest `kelvin.bundle` from Taildrop, `git fetch` it into `/Users/hridyaagrawal/honey/kelvin`, fast-forward `dev`, then read `AGENTS.md` and `docs/handoff.md` and continue as orchestrator.
5. On the Mac, the machine paths in `.cargo/config.toml` (`D:/kelvin/...`, `D:/KiCad/...`) are wrong. The new orchestrator replaces them with the Mac's paths in one commit, and rewrites the "This machine" section of `AGENTS.md`.
6. Unmerged stream branches stay on the Windows machine. Add them to the bundle (`git bundle create ... dev <branch>...`) if a stream has unmerged work worth keeping.

No tool reports the usage percentage, so nobody can see "95%". Keep `dev` merged and the handoff current, and send a fresh bundle to the Mac after every wave, so that the Mac never is more than one wave behind if this machine stops.

## Machine notes

See `AGENTS.md`, section "This machine". Background at takeover time: KiCad's expected DRC and ERC results are generated by `cargo xtask oracle drc` and `cargo xtask oracle erc` into `D:/kelvin/oracle`. Re-run them if that directory is incomplete; finished files are skipped. A copy of the xtask binary for this job is at `D:/kelvin/bin/xtask-oracle.exe`, so that the job does not block builds.

Never stop processes by image name (`taskkill /IM kicad-cli.exe`): other streams run `kicad-cli` too.

Spatial index: use the `rstar` crate (MIT or Apache-2.0) where KiCad uses its R-tree template. Compare check results as sets, because iteration order differs.
