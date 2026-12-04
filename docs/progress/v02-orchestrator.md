# v0.2 orchestration

Started 2026-12-03 on the MacBook. The user's order: implement every pillar of `docs/plans/2026-12-03-kelvin-v02-design.md`, Sonnet 5.5 for most agents and Opus 5.5 for the hard ones, every result reviewed by a critic, up to about 10 agents at once ("eight is a soft limit. you can go higher to like 10"), builds may run on the Windows PC.

## Setup

- Integration branch `v02` (from `ui/porcelain` `f4229c6c1`). Lane branches `lane/<name>`, worktrees `/Users/hridyaagrawal/Honey/kelvin-wt/<name>`.
- Briefs: `docs/briefs/v02.md` (machine and bar), `docs/briefs/v02-lanes.md` (scope per lane).
- Mac builds: `~/kelvin-build/lane-cargo <lane> ...` (4 build slots, 6 jobs each, disk floor 12 GB). Targets `~/kelvin-build/target-<lane>` were APFS clones of `~/kelvin-build/target-base` (full debug build of `v02`, 6 min, 10 GB).
- PC builds: `~/kelvin-build/pc-sh <lane> '<cmd>'` pushes a snapshot commit of the Mac worktree to the bare repo `win-pc:/c/kelvin-build/v02.git` (remote `pcv02`, new history only) as `refs/snap/<lane>`, checks it out in `D:/kelvin/build/v02-<lane>`, runs with `CARGO_TARGET_DIR=D:/kelvin/build/target-v02-<lane>` and scratch `D:/kelvin/build/tmp-v02-<lane>`, so a PC lane writes nothing to drive C. Floors: D 25 GB; C 2 GB as a last-resort stop only (2026-12-04 01:45: the user's other project `phonedriver` builds in `C:\pd-v2` and filled C to under 10 GB; a PC lane keeps nothing on C, so the stop was lowered; never touch that project) (2026-12-04: C fell to 19.8 GB from activity outside the lanes, the lanes held about 250 MB there; the user's 20 GB floor for C was about builds on C). `C:/kelvin-build/user-files-check` already fails on a `kicad_common.json` write of 2026-11-24, before v0.2.
- 2026-12-04 00:40: the Mac disk fell from 46 GB to 10 GB free in the first hour: each lane's incremental cache held 5 to 11 GB and the APFS clones stopped sharing as soon as a lane rebuilt. `lane-cargo` now sets `CARGO_INCREMENTAL=0` and can be paused with `~/kelvin-build/slots-paused`; every `incremental` folder, `target-base` and the old packaging stages (`pkg`, `pkg-lite`, `dmg`, `dmg-lite`, regenerable with `xtask package`; the user's `~/Downloads/Kelvin.dmg` is untouched) were deleted: 44 GB free, lane targets 3 to 8 GB each.
- The Mac mini has 3.3 GB free: no builds there.

## Lanes (wave 1, started 2026-12-03)

| Lane | Model | Builds on | Scope |
| --- | --- | --- | --- |
| ax | Opus 5.5 xhigh | Mac | AX facade, MCP v2, `kelvin ax`, revision cache, attach render |
| plugins | Sonnet 5.5 high | Mac | QuickJS Code Mode `execute`/`search`, manifests, hot reload, `plugin test`, Python worker, app mounts |
| studio3d | Opus 5.5 high | Mac | Studio PBR 3D, presets, capture |
| export3d | Sonnet 5.5 high | Mac | `.glb`, `.pcb3d`, procedural packages, model discovery |
| smooth | Opus 5.5 high | Mac | frame time and memory on jetson |
| craft | Sonnet 5.5 high | Mac | smart guides, inertia/pinch, routing HUD, rubber-band move |
| ship | Sonnet 5.5 high | Mac | 24 failing app tests, data safety, macOS accessibility, porcelain surfaces, update check |
| fab | Sonnet 5.5 high | PC | fab bundle presets, iBOM, via stitching, stackup presets |
| diff | Sonnet 5.5 high | PC | visual diff overlay, review mode and pins, `kelvin pcb diff` strips (started 2026-12-04) |
| parity | Opus 5.5 high | PC | engine load/save parity: bus aliases lost when saving KiCad 9 projects (found by `diff`), the class of KiCad 9 constructs the v10 writer drops, jetson first-saves drift (started 2026-12-04) |
| parts | Sonnet 5.5 high | PC | LCSC/MPN import, `create-part` from a spec (started 2026-12-04) |

## Events

- 2026-12-04: `plugins` reported done except the ax binding (`583db4ee9..48db9031e`). Critic started (Opus, findings to `~/kelvin-build/critic/plugins.md`). The follow-up merges `lane/ax` into `lane/plugins` directly; neither goes into `v02` before its critic.
- Disk: `lane-cargo` prunes its own target after each run (`~/kelvin-build/prune-targets <lane>`, keeps the two newest artifacts per crate); `pc-sh` does the same on the PC (`D:/kelvin/build/prune-target-dir.py`) and builds non-incremental.

- 2026-12-04: `fab` reported done; critic (`~/kelvin-build/critic/fab.md`): outputs match all three houses, preflight weak (DRC errors only warn, missing edge/hole rules, wrong PCBWay ring, layer-count limits, `pcbway-6`). Follow-up fixing all 12 on Sonnet.
- 2026-12-04: `studio3d` reported done; critic started (runs the 3D oracle gate on the PC, since the Mac has KiCad 10.0.7 only).
- 2026-12-04: `plugins` critic (`~/kelvin-build/critic/plugins.md`): blocker, `plugin test` skipped the trust check; UI-thread engine reads; runaway writer bound by 120 s only; duplicated `plugin` tool. Follow-up on Opus fixes all and binds to `lane/ax`.

- 2026-12-04 03:00: Mac disk at 7.6 GB again. Causes: `lane-cargo` assigned zsh's read-only `status`, so every run exited 1 and never pruned (fixed: `rc`; found by the ship lane); 17 GB of `instruments*.ktrace` scratch from the smooth lane's `xctrace` runs in the system temp folder (deleted; brief rule added). 29 GB free after.

- 2026-12-04: `studio3d` critic (`~/kelvin-build/critic/studio3d.md`): classic invariant holds (3D gates 60/60 and 66/66 on the PC, default `pcb render` byte-identical on 9 PNGs); 8 important look defects (premultiplied alpha, dark board edge, MSAA before tonemap, no key specular, relief sawtooth, mask energy, jetson measured without models, Studio on an unmasked board). Follow-up on Opus. Decision: Studio shows the board as manufactured (mask and silkscreen on) whatever KiCad's plot preset; Classic keeps KiCad's behaviour.

- 2026-12-04: fab follow-up fixed all 12 findings (36 engine and 22 CLI tests on the PC; 144/152 bundle files byte-equal to kicad-cli, the 8 others differ by the critic's finding 6). Orchestrator decision: the CSV formula guard stays only in the iBOM's spreadsheet export; house upload files carry values as the board holds them (a `'+5V` would reach the house's parser) (`001a3e191`). **`lane/fab` merged into `v02` (`9fc6c8484`)**; `cargo check --workspace --all-targets` on the PC: 0 errors. The orchestrator runs merge checks on the PC through `pc-sh v02` (`kelvin-wt/v02` is a symlink to the main checkout).
- 2026-12-04: `craft` critic (`~/kelvin-build/critic/craft.md`): no blocker; routing card lags and hides under panels, rubber-band M costs 8x at p95 (default only if within 2x, else KiCad's plain move stays default), pair length counts only this route, flipped-board box selection, guide visibility. Follow-up on Sonnet.
- 2026-12-04: `ax` reported done (`333855f5f..e2fa5a102`): tools/list 159k to 1.5k tokens, jetson five tasks 1.23 MB to 7.9 KB, warm render median 16 ms, region DRC 19 to 64 ms. Critic started.
- Note: until 03:00 on 2026-12-04, `lane-cargo` exited 0 even when cargo failed (the `status` bug). Test results reported before then rest on the printed output, not the exit code.

- 2026-12-04: `ship` reported done (0 failing of 1667 app tests; data-safety faults reproduced and fixed; macOS empty tree = the mini driver's missing grant; 1073 scenes audited; update check). It opened a Kelvin window on the MacBook screen for about ten minutes by launching the app binary instead of the test binary (its runner now takes the name from cargo's output). Critic started.
- 2026-12-04: `ax` critic (`~/kelvin-build/critic/ax.md`): numbers and TOON (strict decode equals JSON on 35 replies) hold; blocker B1: region DRC reports clean where the full DRC has errors (keeps a violation only by marker position; sub-board misses text); 11 important (nm in `edit`, silent filters, names not accepted back, render rebuild 5-9.6 s after an edit, attach on the UI thread, agent undo reverting the user's edit). Follow-up on Opus xhigh; the plugins follow-up was told to keep its binding thin and re-merge `lane/ax`.

- 2026-12-04: PC drive C at 1.3 GB, still falling (the user's `phonedriver` builds in `C:\pd-v2`). `pc-sh` now sets `CARGO_HOME=D:/kelvin/build/cargo-home`, so PC lanes write nothing to C; the C stop is 300 MB. The user was told.

- 2026-12-04: `export3d` reported done (`5f08867eb..a5de08db7`): glb validates with 0 errors on 9 boards, pcb3d loads in pcb2blender's reader, 709 footprint kinds get a synthesized stand-in. Critic started. At merge with `studio3d`: expect a conflict in `viewer3d/mod.rs build()` (keep `StudioScene::new` after `load_3d_models`), then wire `ModelCache::with_installed_libraries()` and `synth::with_stand_ins` into `pcb render --studio`.

- 2026-12-04: `smooth` reported done (`026de03d2..3aa24c6ba`): every jetson gesture but route at main-thread p95 < 8.33 ms; pan GPU p95 10.04 to 6.81 ms; route commit 463 to 205 ms. Unmet: router moves (KiCad's walkaround, ~15 ms per move on the UI thread), split-redraw GPU frames 15-19 ms, memory at rest 2.2 GB (claimed floor ~1,040 MB). Critic started and asked for recommendations on the router and memory decisions, which the orchestrator takes after the review.

- 2026-12-04: `ship` critic (`~/kelvin-build/critic/ship.md`): 24/24 original tests and 34/34 new pass, no test weakened, saves safe under kill -9, full disk, read-only folder. Important: stale v0.1 autosave offered as newer with Restore as default; update request before the wizard's network question and stored in KiCad's own setting; CLI `--force` now replaces read-only files; first-save backup freezes the UI. Suspected file drift on jetson's first saves and after `upgrade --force` (needs the KiCad comparison on the PC). Follow-up on Sonnet, including the parity investigation.

- 2026-12-04 05:40: Mac disk at 200 MB free: swap had grown to 34.5 GB (the export3d critic's pcb3d run on VCU118 reached a 75 GB footprint). Builds paused, `lane-cargo` lowered to 3 slots of 5 jobs, memory rule added to the brief; 28 GB free after swap released.
- 2026-12-04: `export3d` critic (`~/kelvin-build/critic/export3d.md`): glb placement equals KiCad's own glb (170/170, 56/56 with odd transforms), 0 panics in 528 runs; blocker: pcb3d OOM on VCU118; stand-in heights low on many THT/passive classes, matcher false matches, stand-ins on by default in the classic view, pcb3d plots from the saved file, 3 GB peak, paste is 46% of jetson's glb. Decision: stand-ins default on in Studio, off in Classic (one switch), a hide switch in both. Follow-up on Sonnet.

- 2026-12-04: `smooth` critic (`~/kelvin-build/critic/smooth.md`): correctness holds (21/22 settled snapshots byte-identical, one timing-only difference); the 120 Hz split budget is a net regression (more frames over 8.33 ms, longer visible settle); the route-commit gain is CPU-only (wall unchanged); frame wall times miss the targets; the 1,040 MB "floor" is the current design (critic's estimate 850 to 950 MB); the router is not blocked. Decisions: revert the budget unless a pixel-cost model makes parts fit; router on a worker thread with coalesced pointer moves (command API unchanged); merge coverage channels, target under 1,000 MB. Follow-up on Opus.

- 2026-12-04: `studio3d` follow-up closed every critic finding (straight alpha, edge albedo, MSAA tonemap, slope map, Studio shows mask and silk, navigator without a classic redraw; app p95 2.10 ms on jetson with models). Merged into `v02` as `33484f650`; PC `cargo check --workspace --all-targets`: 0 errors.
- 2026-12-04: `plugins` follow-up closed every critic finding (plugin test trust, MCP 12 tools at ~2,236 tokens, jetson task in 2 calls at ~324 tokens). Not merged: it waits for `lane/ax`; its temporary `Ax::scope` gives way to the facade's scope API at merge.
- 2026-12-04: `parity` fixed the bus-alias loss on save (jetson netlist 0 diff, `cargo xtask sch-open-save`). Decisions sent: port KiCad's first-save `.kicad_pro` creation and legacy-settings move, CRLF per platform only if KiCad 10.0.8 writes it (proved unstripped on the PC), find the flaky D3D shader-cache test's cause. Critic after that.
- 2026-12-04: an outside tester reported that DRC crashed on the public release `v0.1.0-preview.1` (platform and board unknown; the tester patched it locally with Claude). Lane `drccrash` (Opus, worktree `kelvin-wt/drccrash`, branch `lane/drccrash` from `main`) reproduces DRC from every app entry point on the whole corpus and on edge-case boards, on macOS and Windows, and fixes each cause; the fix goes to `main` as a patch release and into `v02`.
- 2026-12-04: `parts` reported done (`57961fb2b..9c009cf79`): LCSC import (symbol, footprint, 3D, stock) with 0 checker messages on 5 fixtures, search, `lib create-part`, chooser paste row, offline cache. Hard parts miss the 3 s bar on first import (XC7A35T 9.8 s). Open: EasyEDA replies recorded in the repo (licence), footprint preview fits texts (KiCad leaves them out), pre-existing `kicad-cli-check` failure on `xtask/fixtures/savecopy/savecopy-oracle.cmd:31` (from `e1ab24016`). Critic started.
- 2026-12-04: `diff` reported done (`20b75f048..0c966a22d`): UUID-matched board and schematic diff, `pcb diff`/`sch diff` (text, markdown, JSON, PNG strip), read-only review mode with swipe and pins; jetson version switch 2.7 ms on the PC; RoyalBlue strip 10.8 s (85 % outline-font painting). No `kelvin ax diff` yet (needs `lane/ax`). The bus-alias loss it found is the one `parity` fixed on `lane/parity`. Critic started.
- 2026-12-04: seven tests fail on `v02` (6 app incl. `viewer3d::export` from `studio3d`, 1 render shader-cache flake). Lane `v02tests` (Sonnet, `kelvin-wt/v02tests`) finds each breaking commit and fixes code or test with reasons.
- 2026-12-04: `parts` critic (`~/kelvin-build/critic/parts.md`): KiCad re-saves all imported files unchanged, re-import idempotent, traversal blocked, 3D placement right. Blocker: an import can overwrite another part's 3D model (same source title). Important: User.4 lead keep-outs make KiCad report "does not match library", USB-C hole clearance, wrong power pin types (RP2040 7 of 57), EasyEDA orientation instead of KLC, broken recoveries, orphan files, clone ranked over the exact part, no agent command, 232 KB of recorded EasyEDA replies. Decisions: unique model names, KLC conventions with DRC warnings on, stock-library pin types, engine commands not MCP tools, no recorded third-party replies in the repo (hand-written fixtures). Follow-up on the lane's thread.
- 2026-12-04: `diff` critic (`~/kelvin-build/critic/diff.md`): no false changes on KiCad 10 files or re-saves, edit cases right, no writes. Blockers: legacy UUID-less files report false changes against themselves; `.brd` accepted then fails. Important: a net rename floods the report, unnamed pad edits, strip crops without marks, `vcs.compare` sends every change twice. Decisions: content matching in the diff layer for UUID-less items with a corpus self-diff check, rename folding, structured-only replies, text shape reuse. Follow-up on the lane's thread.
- 2026-12-04: `craft` follow-up closed all six critic findings and the suspected items (`d8eb0a2a9..90ee818e4`): card tracks 419 to 0, rubber-band move p95 1.07x to 1.62x of plain move (was 8.4x), so M keeps wires by default per the decision; guides as magenta tokens with a casing. Strips judged (route card, pair card, jetson guides dark). Merged into `v02` as `ab7242a9f`; PC `cargo check --workspace --all-targets`: 0 errors. Open, outside the lane: pressing fix in the middle of a differential pair drops the engine's router tool while the app still shows routing (for the router work after `smooth`).

## Process

1. A lane ends its turn with a report. The orchestrator reads the diff (`git log v02..lane/<name>`), then starts an independent critic (Opus 5.5, fresh context, given the diff range and the lane's section, not the lane's conclusions).
2. Findings that are small: the orchestrator fixes them. Larger ones: a follow-up agent in the same worktree with the critic's findings.
3. Merge into `v02` with `cargo check --workspace --all-targets` and the lane's own tests; `ax` facade merges early so `plugins` can bind to it.

## Wave 2 queue

`bench-ax` (after ax and plugins); GPU visual diff, review mode and `kelvin ax diff`; split view with live schematic-to-board sync and inline BOM; multi-project tabs; `Cmd+J` agent bar; part import by LCSC/MPN and datasheet-to-part; panelizer; Open in Blender; first-party plugins wrapping fab, stitching, iBOM; spatial design review; on-demand 3D model cache; Windows installer and Linux AppImage; merge `v02` into `main` at the end.
