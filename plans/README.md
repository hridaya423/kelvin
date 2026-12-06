# Kelvin v0.2 Improvement Plan Index & Orchestration DAG

- **Baseline commit**: `7a14361b8` (branch `v02`, 2026-12-05)
- **Scope**: Full-stack deep audit of Kelvin `v0.2` across **Engineering & Security**, **Speed & Memory**, **AX & Token Efficiency**, and **UX/UI & Polish**.
- **Design for cheap execution**: Every plan file (`001`–`013`) is 100% self-contained with drift checks, verified source excerpts, exact build/test commands, strict in-scope/out-of-scope file lists, step-by-step verification gates, done criteria, and STOP conditions so smaller/cheaper lane agents (e.g. Sonnet) can execute them with zero prior conversation context.

## Orchestration Rules (Zero-Conflict Execution)

1. **One plan = one branch = one worktree = one build dir** (`CARGO_TARGET_DIR=C:/kelvin-build/target-<lane>` on Windows PC via `~/kelvin-build/lane-cargo <lane>` / `~/kelvin-build/pc-sh <lane>`).
2. **Never run two plans that share an in-scope file in the same wave.** The 4-wave DAG below is mathematically verified to have **zero overlapping file edits** within each wave and peaks at 6 parallel lanes (well within the 15-lane cap).
3. **Mandatory gates on every lane before merge**:
   - Drift check at top of the plan passes (or diff inspected).
   - `xtask comments` exits 0 (zero Rust comments outside `// Port of ` / `// Forced by `).
   - Plan-specific unit/integration/oracle tests pass with fresh observed output.
   - UI/3D plans (`004`, `008`, `011`, `012`) include `--snap` screenshots judged visually against `docs/design-bar.md`.
4. **The orchestrator updates the Status column below** as each lane moves `not started` -> `in progress` -> `done` (or `blocked`). A lane does not edit this file.
5. **Lane rules** (machine, builds, proof, report) are in `docs/briefs/v02-fix-lanes.md`; it wins over a plan's command table and branch name. Lane name = `p<plan number>`.

## Execution DAG (4 Parallel Waves)

```
WAVE 1 (P0 Security + P0 Correctness + P0 UX + P1 VRAM/RAM — 6 parallel lanes, 0 file overlap)
  ├── Plan 001 (P0 Security)  : Localhost 47913 auth + Mode::Park gate + ghost reply fix
  ├── Plan 002 (P0 Bug)       : Monotonic design_generation + saving.rs dirty loss + LiveConnectivity
  ├── Plan 003 (P0 Security)  : Blender injection + HTTP transport + plugin trust + 25 ms watcher
  ├── Plan 004 (P1 Perf/VRAM) : 2D coverage array MRT/Clear + parked-tab VRAM + Metal timestamps
  ├── Plan 005 (P1 Perf/RAM)  : Drop CPU prim shadows + Shared<ZoneTriangulations> + ax::Scene Board
  └── Plan 011 (P0 UX)        : Stale ghost banner + Agent Bar fixes + Studio capture progress/cancel + HUD panels
           │
           ▼  (Merge Wave 1 into v02, run smoke check)
WAVE 2 (P0 AX + P1 Inc-DRC/QuickJS + P1 UX Polish + P2 Studio 3D — 4 parallel lanes, 0 file overlap)
  ├── Plan 009 (P0 AX)        : Attached search docs + kelvin.d.ts/reference.rs + prompts/hints + truncation + pad UUID + droid
  ├── Plan 007 (P1 Perf/AX)   : Incremental AX region DRC (zone R-tree/cache + global scope) + warm QuickJS pool
  ├── Plan 008 (P2 Perf/3D)   : Single BoardAdapter + half-res bilateral SSAO + bake reuse + zero-copy glTF/pcb3d + VRML drill audit
  └── Plan 012 (P1/P2 UX)     : PRESS_SCALE + reduced_motion + a11y focus/roles + Split 3D/Auto-Sync + copy + theme ratchet
           │
           ▼  (Merge Wave 2 into v02, run smoke check)
WAVE 3 (P1 UI Offload + P1 AX 9-Tool/Diff-Pair — 2 parallel lanes, 0 file overlap)
  ├── Plan 006 (P1 Perf/UI)   : Offload plugin preview + 1.5 ms step + async sheet ghost + snap cache + route_hud/smart_guides index
  └── Plan 010 (P1 AX/Tokens) : StickHub QFN diff-pair fix + CommandDef/QueryDef capabilities + 9-tool MCP + 3-repeat bench-ax
           │
           ▼  (Merge Wave 3 into v02, run full test suite)
WAVE 4 (P2 Final Architecture & Hygiene — 1 lane)
  └── Plan 013 (P2 Refactor)  : Extract kelvin-ax (invert app->cli) + png 0.18 + AppGlobal/TabState + comments + fallible spawns/drop pool
```

### Why the Wave Boundaries Matter (Shared-File Serialization)

- `crates/app/src/shell/attach.rs`: touched by **001** (Wave 1) -> **009** (Wave 2) -> **006** (Wave 3).
- `crates/plugins/src/host.rs` & `crates/cli/src/session.rs`: touched by **001** (Wave 1) -> **009** (Wave 2) -> **010** (Wave 3).
- `crates/engine/src/ax/scene.rs` & `ax/region.rs`: touched by **005** (Wave 1) -> **007** (Wave 2) -> **013** (Wave 4).
- `crates/app/src/viewer3d/studio.rs` & `stage.rs`: touched by **011** (Wave 1) -> **008** (`studio.rs:65-110`) & **012** (`stage.rs:224`) in Wave 2 (non-overlapping files between 008 and 012!).
- `crates/app/src/shell/tools/route_hud.rs` & `smart_guides.rs`: touched by **011** (Wave 1) -> **012** (Wave 2) -> **006** (Wave 3).
- `crates/app/Cargo.toml`, `Cargo.toml`, `workspace/mod.rs`: isolated to **013** (Wave 4).

## Plan Status Table

| # | Plan | Wave | Priority | Effort | Risk | Category | Depends on | Status |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 001 | [Authenticate localhost attach port 47913 & Mode::Park gate](001-attach-security-and-park-gate.md) | 1 | P0 | M | MED | security | none | done (merged `0e25538fe`, three rounds, two security reviews) |
| 002 | [Monotonic design_generation, saving.rs dirty safety & LiveConnectivity](002-engine-draft-generation-and-save-safety.md) | 1 | P0 | M | MED | bug | none | done (merged `d6cc7b929`; step 1 not needed, see note) |
| 003 | [Blender injection, HTTP transport, plugin trust & watcher polling](003-http-blender-trust-and-watcher-hardening.md) | 1 | P0 | M | LOW | security | none | done (merged `b7b4dd91a`, two security reviews) |
| 004 | [2D coverage array MRT/Clear, parked-tab VRAM & Metal timestamps](004-2d-coverage-mrt-vram-and-parked-tabs.md) | 1 | P1 | L | HIGH | perf | none | steps 1, 2, 4 merged (`681137f46`); step 3 not built (see Results); follow-up in work (lane p004) |
| 005 | [Drop CPU prim shadows, Shared<ZoneTriangulations> & ax::Scene Board](005-ram-footprint-cpu-prims-and-shared-board.md) | 1 | P1 | L | MED | perf | none | done, targets not met (merged; steps 1 and 3 rest on wrong premises, see Results) |
| 011 | [Stale ghost-diff banner, Agent Bar states, Studio capture & HUD panels](011-ux-broken-states-agentbar-and-studio-capture.md) | 1 | P0 | M | LOW | ux | none | done (merged `ebf545719`) |
| 009 | [Attached search docs, kelvin.d.ts/reference.rs, prompts, truncation & droid](009-ax-attach-search-sdk-discovery-and-prompts.md) | 2 | P0 | M | LOW | reliability | 001 | in progress (lane p009) |
| 007 | [Incremental AX region DRC (zone cache/global scope) & warm QuickJS pool](007-incremental-ax-region-drc-and-warm-quickjs.md) | 2 | P1 | L | HIGH | perf | 005 | in progress (lane p007) |
| 008 | [Studio 3D single BoardAdapter, half-res SSAO, bake reuse & 3D exports](008-studio3d-single-adapter-halfres-ssao-and-exports.md) | 2 | P2 | L | MED | perf | 011 | done (merged `646b0c3d7`; step 3 skipped, step 5 partly, see Results) |
| 012 | [Press scale, reduced motion, a11y, Split 3D/Auto-Sync, copy & theme ratchet](012-ux-press-scale-a11y-tokens-and-split-polish.md) | 2 | P1 | L | LOW | ux | 011 | done (merged `9a0778e68`) |
| 006 | [UI-thread offloading (preview/ghost/1.5 ms step) & drag snap/spatial caches](006-ui-thread-offloading-and-drag-snap-cache.md) | 3 | P1 | M | MED | perf | 001, 009, 011, 012 | not started |
| 010 | [StickHub QFN diff-pair, CommandDef/QueryDef capabilities & 9-tool MCP](010-ax-tokens-diff-pair-and-9-tool-mcp.md) | 3 | P1 | L | HIGH | reliability | 001, 009 | not started |
| 013 | [Extract kelvin-ax, unify png 0.18, AppGlobal/TabState & spawn/drop cleanup](013-architecture-cleanup-and-workspace-hygiene.md) | 4 | P2 | L | MED | refactor | 001–012, 014 | not started |
| 014 | [Per-layer coverage tile store (jetson coverage VRAM 502 MB to about a quarter, same pixels)](014-2d-coverage-tile-store.md) | 2 (after the 004 follow-up) | P1 | L | HIGH | perf | 004 | in progress (lane p014: steps 1 and 1b done, truth test 0 misses in 88 frames on both adapters, 32-pixel tiles; step 1c in work; steps 0 and 2 to 6 after the p004 follow-up merges, same files) |

## Expected Quantitative Impact

- **Security & Correctness (Plans 001–003)**: Closes browser-to-localhost CSRF/RCE on port 47913, immediate side effects before proposal approval, Blender Python injection, HTTP credential leak/OOM, Python plugin trust bypass, draft cache staleness, save dirty-state loss, and ratsnest panic cascades.
- **Speed & Memory (Plans 004–008)**:
  - 2D coverage VRAM: parked-tab VRAM leak eliminated (plan 004). A shown jetson board: 502 MB -> about 125 to 150 MB with plan 014 (20,576 of 129,780 tiles hold coverage at fit view, measured; the earlier 40 to 80 MB rested on a wrong tile count).
  - Resting RAM on `jetson-agx-thor-baseboard`: 2,411 MB -> targeting <600 MB (combined Plans 004 + 005).
  - 2D pan CPU & 120 Hz pacing: eliminates 25+ LoadOp::Load clear passes and enables Metal pass-level GPU timers + Split View pacing.
  - AX post-edit DRC latency: ~4.2 s CPU (500 ms warm) -> targeting <50 ms warm; QuickJS cold start eliminated via warm isolated worker pool.
  - Studio 3D: halves `BoardAdapter` build work; close-up frame time ~10.97 ms -> <8.33 ms via half-res bilateral SSAO.
- **AX & Token Efficiency (Plans 009–010)**: Restores live SDK + shell search in attached GUI mode, fixes namespace parser and `kelvin.export` discovery, fixes QFN diff-pair turns, replaces heuristic capability checks with typed `CommandDef`/`QueryDef` metadata, and cuts MCP tool surface to 9 tools (8 attached).
- **UX/UI & Polish (Plans 011–012)**: Restores stale proposal banner, fixes 5 Agent Bar defects, adds live Studio capture progress + cancel, completes keyboard a11y + reduced motion + press-scale/theme ratchet, and adds Studio 3D Split View + Auto-Sync toggle.

## Vetted Rejections (Do NOT Implement)

Two initial audit findings were verified directly against live source at `7a14361b8` and **explicitly rejected** so future agents do not waste cycles on false positives:

1. **`crates/app/src/simulator/mod.rs:691` (`Colors::cold()`)**: Appears only inside a `#[test]` function, not in production rendering or runtime UI code. No fix needed.
2. **`crates/app/src/preferences/adapter.rs:71` (`unsafe { std::env::set_var(...) }`)**: Called exclusively from `crates/app/src/main.rs:104` (`apply_at_start()`) synchronously at process startup before worker threads are spawned. No data race exists; keep as-is unless `apply_at_start` is ever moved post-spawn.

## Results

- **002 (2026-12-05)**: the audit's stale-cache claim does not hold. `next_revision` draws from `newest_revision`, which `take_back` never rewinds, and every cache reader asks for the exact revision, so a cache built inside a draft is never served afterwards; `inspect_parked` hands `look` a `&Design`, not the engine. Two tests pin it (they pass on the unchanged code and fail if `newest_revision` is rewound). No `design_generation` was added: plans 007 and 013 must not assume one. Fixed: a save that fails after the board was taken for a later write (in `shell/saving.rs` and in `core/save.rs`) keeps its documents unsaved; a ratsnest worker panic or a thread that does not start rebuilds the connectivity from the board.
- Follow-ups found by lane p002 (not fixed): `ax/check.rs:309,344` a check inside a draft replaces the committed revision's DRC report (for the lane of plan 007); `core/draft.rs:176` rewinding every change then aborting leaves the document marked unsaved; `core/draft.rs:197` a caught panic in `look` leaves the previewed changes in the design; the background cache warm-up is skipped after an aborted draft (`revision_cache.rs:20`).
- **011 (2026-12-05)**: all four steps done and merged. The route HUD obstacle key is `sync` (not `sync-row`, a full-width centring row), plus `bom`. Orchestrator's edit after review: the Agent Bar's waiting row has a quiet Accept, so the proposal card keeps the one primary action. Follow-ups for the lane of plan 012: the proposal card still offers Accept beside "No longer applies" (disable it when the proposal is stale); at a 640 px window the proposal card covers part of the Layers panel; `PROPOSAL_CARD_H` (160 + 18 per command) estimates the card's height instead of measuring it; at 960 x 640 the transcript beside a waiting proposal shows only the last step lines and needs a scroll; `clear_of_navigator` repeats the navigator's size rule from the renderer.
- **005 (2026-12-05)**: two of the plan's three premises are wrong, measured on jetson. (1) `Board::clone()` does not copy the zone triangulations: the 34,252,288 B of triangle data is already behind `Arc`; a clone copies a 10,512 B table. No `Shared<ZoneTriangulations>` was added, and sharing the table would let one board's refill evict another's entries. (3) The CPU primitive copies cannot be released: picking, patching, the `share_with` diff and the digest read them after upload; there is no staging copy and `GpuPrim` has no padding (2,874,154 x 40 B + 569,203 x 32 B = 133,183,856 B, unchanged). Done: an `ax::Scene` holds 1 `Board` instead of 3 (the stored `frame` was never read; the propagated board became the list of items it renetted), about 1 MiB per scene; scene gate 0 differing on 3 boards before and after. Plan 007 starts from this `Scene`. The resting-memory target is not reached by plans 004 and 005; the lane's measured lead for a new plan: 2,811,137 of jetson's 2,874,154 primitives are segments or polygon edges that waste 12 B each, so a 28 B record saves 33.7 MB on the CPU and the same on the GPU (new pools and shader paths, pixel parity as the gate).
- **004 (2026-12-05)**: merged: a parked renderer releases its coverage and targets (jetson: 502,272,000 B of coverage to 0, about 20 MB kept for the composed picture so a tab return shows no blank frames); full redraws clear on load (no pixel change on the RTX; on the Intel UHD 770 the old path dropped parts of the drawing sheet and the new one draws them); the GPU timer works through pass timestamps where encoder timestamps are missing (Metal: scene samples n=56) and attributes readings per canvas in split view. Not built: the chunked coverage array (step 3). The array must persist per layer across frames, because the in-place redraw of hover, drag and net highlight rasterizes only the changed layers and recomposites all, and the composite rounds to 8 bits once after the last layer; a shown renderer still holds 502,272,000 B on jetson. The exact route is a per-layer tile store (design note in work by the lane: `docs/plans/coverage-tile-store.md`). Budgets and the cost model were not touched (orchestrator's ruling). Follow-up in work: the cause of the dropped geometry on Intel in the partial redraw paths, the stale zoom detail on a tab's first split redraw, timer robustness.
- **012 (2026-12-06)**: all six steps and the five follow-ups of 011 done and merged (`9a0778e68`). Merge check on the PC: `cargo check --workspace --all-targets` exit 0; app tests `keyboard workspace ghost_diff agentbar theme` 114 passed, 0 failed; comments 0 forbidden. The orchestrator read the split, sync, stale-proposal and card-height diffs and judged the renders (Board | 3D split, the check switch, stale proposal at three sizes, focus rings, both themes). With the board check off, a list from an older revision is never shown as current (`off_view` needs `checked == asked == revision`). Follow-ups, not fixed: with a part selected, Tab cycles inside the inspector and never leaves it; in the Board | 3D split the board's tool strip is centred on the window and straddles the divider; the split divider's focus ring shows only its left edge; `toast_with_action` has no caller; buttons built with `Button::new` have no press scale; a narrow 3D pane crops the board until the user zooms out; a new proposal inherits the last card's height for one frame (`card_bottom`). Plan 008 (lane p008) will meet this merge in `viewer3d/stage.rs`, `studio.rs`, `models_panel.rs`.
- **003 (2026-12-06)**: merged (`b7b4dd91a`) after four rounds and two security reviews. Merge check on the PC: workspace check exit 0; `kelvin-plugins` 63 passed; engine `http_lib` and `project::pcm` 62 passed; `plugin_watch` 5 passed; comments 0 forbidden; network-check 0 attempts. The audit's Blender injection was not exploitable; the real holes were in trust and in the HTTP client. In: every file that can run is under the trust hash, and a project plugin's compiled cache files are deleted before each run (trust does not cover them; a file that cannot be deleted refuses the run by name); Python's cache is Kelvin's own folder, one per plugin; a request body is not resent to another origin on a 307 or 308 (deviation recorded); size limits hold on every reply; the watcher scans every 25 ms for 2 minutes after a change and every 500 ms when idle. Open, recorded in `docs/progress/v02-p003.md`: no total deadline on a slow error body (77 s for 11 bytes); the PCM size is the repository's word; a window between the hash and the import; cancelled connect threads; the watcher's stamp misses a same-size edit while a file in the plugin is dated in the future; a `__pycache__` that is a link to a folder inside the plugin is not entered, so a `.pyc` there at trust time stays (it is under the hash); a killed process leaves its temporary cache folder.
- **008 (2026-12-06)**: merged (`646b0c3d7`). Merge check on the PC with 003, 008 and 012 together: workspace check exit 0; `kelvin-render` 127 passed and 1 integration test; engine `vrml` and `model3d` 77 passed; app `viewer3d` and `workspace` 85 passed, 2 ignored; comments 0 forbidden. Done: one board adapter (the second one was only built for boards that hide mask or silk under "Follow plot settings": 27 boards, 89,507 objects, 0 differ; allocation 108.3 to 30.3 MB on `CM5_MINIMA_3`); ambient occlusion at half resolution with a depth-aware upsample (occlusion fragments at 2880x1800: 5,184,000 to 1,296,000; the classic renderer is byte-identical); glTF geometry written without temporary byte vectors; 18 of 18 export files equal the baseline. Skipped: bake scratch reuse (84 to 94 MB of video memory held to save 3 to 9 ms per visibility click). Partly: the pcb3d writer borrows the board where nothing changes it; the other copies are needed. Follow-ups, not from this plan: Studio on the Intel UHD 770 draws square speckles with inner geometry showing through some connectors and chips (`~/kelvin-build/tmp-p008/explore/intel-vs-rtx.png`); VRML of a board with no stackup has a black body where `kicad-cli` colours it; one 1 nm pad makes 42 MB of VRML, as in KiCad.
- **001 (2026-12-06)**: merged (`0e25538fe`). Merge check on the PC, `v02` with 001, 003, 008 and 012: workspace check exit 0; engine lib 3094 passed, 0 failed, 24 ignored; app `attach plugins agentbar ghost_diff sim keyboard` 133 passed, 2 ignored; `kelvin-cli` 47 passed; `kelvin-plugins` 76 passed on the second run (the first run had 5 failures while three lanes started their builds: four Python tests waited 30 s for a silent worker and one step-timing test; none failed alone); comments 0 forbidden. In: a token handshake on port 47913; an attached agent's side effects (file writes, programs, downloads) wait for approval or are refused; exports cannot create or replace a design file, write under `.git` or `.history`, or replace a file of another kind; staged writes of an attached agent stay inside the project and the proposal card lists every file call; `sim.*` queries and outside file reads are refused for attached agents. Open, recorded in `docs/progress/v02-p001.md`: HTTP and database libraries reach the network on a read; a preview error can quote an outside source file; `drawing_sheet` can name a worksheet outside the project; CSV and SVG exports write in place; the slot rule locks out a slow client under a raw connection flood; an installed plugin's test and `part.search` reach the network (ruling); safe `sim.*` queries for agents need an allow-list of ngspice directives.
