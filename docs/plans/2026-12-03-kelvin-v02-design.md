# Kelvin v0.2 Architecture & Product Design

**Date:** 2026-12-03
**Status:** Validated design (supersedes early-beta framing; preserves 100% KiCad 10.0.8 file parity and GPL-3.0-or-later license)

## Problem

Kelvin already achieves KiCad 10.0.8 file parity and beats `kicad-cli` on 138 of 138 batch jobs (median 7x faster, 0.22x peak memory). That advantage is mostly invisible to a user opening the app today:

1. **AX bottleneck:** `crates/cli/src/session.rs` exposes ~650 flat MCP tools on `tools/list` and duplicates the entire command enum in both `apply_batch` and `preview_batch`. `crates/cli/src/mcp.rs` duplicates every JSON payload in both `content` and `structuredContent`. `crates/cli/src/render.rs` clones the full `Board` and rebuilds connectivity on every call, and `--attach` filters out `render`.
2. **Legacy 3D visuals:** `crates/render/src/shaders/model3d.wgsl` uses per-vertex Gouraud Blinn-Phong lighting ported from KiCad's old OpenGL path. Users still rely on external tools like `pcb2blender` for clean renders and Blender workflows.
3. **Interactive hitches:** `docs/speed/ranked.md` and `progress.md` record 35-96 ms edit spikes on `jetson-agx-thor-baseboard`, a per-frame drag courtyard query that clones footprints and serializes JSON, 26-29 ms spikes on Apple Silicon (`virtual-fill` and post-drag), 1.1-1.5 GB resting RAM, unmeasured macOS GPU pacing, and an empty macOS release accessibility tree.
4. **KiCad-era workflows and plugins:** `crates/app/src/shell/plugin_runner.rs` ports KiCad's slow external Python runner with no native UI slots or hot reload. Top KiCad pains in `docs/polish/kicad-pains.md` (part import by MPN/LCSC, schematic rubber-banding, split views) remain unaddressed.

## Research Grounding (AX & MCP)

The AX architecture incorporates five findings from 2025-2026 empirical studies and engineering playbooks:

| Source | Core Finding | Applied in Kelvin v0.2 |
| --- | --- | --- |
| [Cloudflare Code Mode (Feb 2026)](https://blog.cloudflare.com/code-mode-mcp/) | Collapsing 2,500 endpoints (1.17M tokens) into two isolate-backed tools (`search`, `execute`) cuts input schema overhead by 99.9% (~1,000 tokens). | Expose a fixed ~1,500-token MCP surface backed by Kelvin's embedded QuickJS runtime. |
| [Anthropic: Code Execution with MCP (Nov 2025)](https://www.anthropic.com/engineering/code-execution-with-mcp) | Running code against typed APIs reduces token usage by up to 98.7% (150k to 2k) and keeps bulky intermediate data out of the LLM context window. | Agents query, filter, compute geometry, and commit batches inside QuickJS so 10,000-pad lists never enter LLM context. |
| [Anthropic: Writing Effective Tools (2025)](https://www.anthropic.com/research/writing-tools-for-agents) & [Phil Schmid (Jan 2026)](https://www.philschmid.de/mcp-best-practices) | Curate 5-15 outcome-oriented tools, replace UUIDs with semantic names, return concise vs detailed formats, make errors actionable instructions, and optimize tools iteratively against evals. | Default refdes/net addressing (`R1`, `U3.14`, `+3V3`), actionable structured errors, and closed-loop tuning via `cargo xtask bench-ax`. |
| [AXI: Agent eXperience Interface](https://axi.md/) & [Armin Ronacher](https://lucumr.pocoo.org/2025/7/3/tools/) | Validated over 915 runs: TOON output saves ~40% tokens vs JSON; minimal 3-4 field rows, pre-computed counts, explicit empty states, contextual `next[]` hints, and CLI+Skill access beat verbose JSON-RPC dumps. | Ship one AX engine behind both `kelvin mcp` (Code Mode) and `kelvin ax` (AXI TOON CLI + installable `SKILL.md`). |
| [PCBWorld (KDD 2026, arXiv:2607.05915)](https://arxiv.org/html/2607.05915) | Across 679 real KiCad boards, closed-loop engine-grounded actions with immediate DRC feedback consistently beat open-loop LLM generation and grid RL. | Expose sub-50ms local DRC checks and spatial neighborhood queries directly inside `kelvin.*` transactions. |

## Core Architectural Unification

One embedded **QuickJS + `kelvin.*` Host API** (`crates/plugins` + `crates/engine/src/ax/`) powers three surfaces simultaneously:

1. **Kelvin MCP v2 (Code Mode):** An agent writes short JS against the typed `kelvin` SDK in a sandboxed isolate.
2. **Kelvin AXI CLI (`kelvin ax`):** Shell-native TOON commands plus `kelvin ax eval` for coding agents running in a terminal.
3. **Hot-Reload Kelvin Plugins:** Promoting an agent's ad-hoc Code Mode script into a permanent UI plugin with porcelain controls, undo, ghost preview, and an MCP tool requires only a `kelvin-plugin.toml` manifest next to the same JS file. Heavy scientific or Blender plugins can opt into a warm persistent Python worker without paying per-call spawn cost.

```
                   +-----------------------+
                   |    kelvin-engine      |
                   | Model, Core, DRC, PNS |
                   +-----------+-----------+
                               |
                   +-----------v-----------+
                   |   AX & Host Facade    |
                   | Refdes Index, Local   |
                   | DRC, Spatial Queries, |
                   | TOON Formatter        |
                   +-----+-----------+-----+
                         |           |
          +--------------+           +---------------+
          |                                          |
+---------v----------+                     +---------v----------+
|  crates/plugins    |                     |   kelvin-render    |
| QuickJS Isolate    |                     | 2D 120Hz + Cached  |
| Warm Python Worker |                     | Annotated Render + |
| Manifest & Test    |                     | Studio PBR 3D +    |
+----+---------+-----+                     | .glb / .pcb3d      |
     |         |                           +---------+----------+
     |         |                                     |
+----v----+ +--v--------------+            +---------v----------+
| kelvin  | | kelvin mcp v2   |            |    kelvin-app      |
| ax CLI  | | Code Mode +     |<-- :47913 -> Rune UI, Split     |
| + Skill | | --attach Live   |            | View, Ghost Diff,  |
+---------+ +-----------------+            | Hot-Reload Plugins |
                                           +--------------------+
```

---

## Pillar 1: AX-First MCP v2, `kelvin ax` CLI, and `bench-ax`

### 1.1 MCP v2 Surface (~1,500 Schema Tokens)

Replace the flat 650-tool default in `crates/cli/src/session.rs` with a curated 8-tool surface (`--full-tools` remains as a compatibility flag):

| Tool | Purpose |
| --- | --- |
| `search` | Run a short JS filter or keyword query over Kelvin's typed API spec and 650 underlying KiCad commands without loading schemas into context. |
| `execute` | Run sandboxed JS against the typed `kelvin` SDK in QuickJS. Reads, filters, computes geometry, runs local DRC, and applies atomic edits (`preview: true` for dry-run / ghost diff) in one round-trip. |
| `summary` | Content-first live snapshot: board outline, layer stack, component/net/unrouted counts, grouped DRC/ERC totals, and contextual `next[]` hints. |
| `check` | Run DRC or ERC (full or region-scoped) returning grouped violations with nearby items, clearance margins, and recovery hints. |
| `render` | Revision-cached PNG render (<20 ms warm) with tight auto-crop (`ref`, `net`, `violation`, or `[x1,y1,x2,y2]`) and optional `annotate: ["refs", "nets", "drc", "ratsnest"]`. Enabled in both headless and `--attach` modes. |
| `open` / `save` | Open or save a `.kicad_pro`, `.kicad_sch`, or `.kicad_pcb` (omitted in `--attach` where the app owns the open project). |
| `plugin` | `list`, `scaffold`, `test`, `run`, `reload` for live plugin authoring and verification. |

### 1.2 Protocol, Representation, and Spatial Primitives

- **Zero duplicate serialization:** Fix `crates/cli/src/mcp.rs` so responses are not emitted twice across `content[0].text` and `structuredContent`. Support `format: "toon" | "json"` (default `toon` for list/table outputs, cutting payload tokens ~40%).
- **Semantic addressing:** Every read and write accepts human identifiers (`R1`, `U3.14`, net `+3V3`, layer `F.Cu`). UUIDs are omitted unless `detailed: true` or `fields` explicitly requests them.
- **Session revision cache:** Cache `ConnectivityData`, spatial R-trees, refdes maps, and `BoardScene` inside `Session` keyed by engine revision so `render`, `check`, and `execute` never clone/rebuild untouched state.
- **Engine-grounded closed-loop helpers (`kelvin.spatial`, `kelvin.drc`, `kelvin.compose`):**
  - `kelvin.spatial.near(refOrPoint, radiusMm, filter)` returns surrounding pads, tracks, keepouts, and courtyards.
  - `kelvin.drc.local(boundsOrRefs)` runs incremental clearance/courtyard checks on modified geometry in <50 ms.
  - `kelvin.compose.*` provides atomic high-level macros (`placeNear`, `align`, `distribute`, `viaStitch`, `fanout`, `routeNet`, `swapPart`).
- **Actionable errors:** Every failure returns `{ error, target, cause, hint }` naming the part/net and the concrete recovery call.

### 1.3 Agent-Ergonomic CLI (`kelvin ax`) + Installable Skill

Expose the same AX facade as a shell CLI for terminal agents (Claude Code, Codex, Droid):
- `kelvin ax` (no args): prints live project state in TOON with pre-computed counts and `next[]` commands.
- `kelvin ax inspect <ref|net>`, `kelvin ax find ...`, `kelvin ax check`, `kelvin ax render ...`, `kelvin ax diff <revA..revB>`, `kelvin ax review`, `kelvin ax eval "<js>"`.
- Truncation with exact size hints (`showing 20 of 412 -- pass --limit or --filter`), explicit `0 matches` empty states, exit code `2` on unknown flags.
- `kelvin ax setup`: installs a compact `SKILL.md` and one-click MCP registration for Claude Code, Codex, Cursor, and Droid.

### 1.4 Live `--attach` & Built-In Agent Prompt Bar (`Cmd+J`)

- **External-agent core with zero bundled keys:** Kelvin itself stays deterministic and ships with no proprietary cloud backend or bundled API keys.
- **In-app QuickJS execution boundary:** When attached over local port `47913` (`crates/app/src/shell/attach.rs`), the QuickJS isolate runs **inside `kelvin-app`** against a fast snapshot of the live `Engine`, while `kelvin mcp --attach` stays a thin stdio-to-TCP proxy. Reads, 10,000-pad filters, and local DRC execute in microseconds with zero IPC chatter, and mutations emit one atomic `Transaction` as a single `Pending` proposal.
- Upgrade port `47913` to also serve revision-cached live `render` calls of the current design, spatial review pins, and hot-loaded plugin invocations.
- **Built-in Agent Prompt Bar (`Cmd+J`):** A lightweight porcelain prompt bar inside Kelvin that delegates to the user's already-installed local CLI agents (`claude`, `codex`, `droid`, or a user-configured BYOK endpoint) over the exact same `--attach` protocol. Users can ask *"build me a via-stitching plugin"* or *"audit my USB-C power path"* without leaving the window, watching live tool progress, hot-loaded plugins, and spatial diffs appear directly on the canvas.
- **Canvas ghost diffs:** Proposals render as spatial overlays (added copper in tinted overlay, moved parts with motion arrows, live DRC delta badge) with one-key Accept / Reject and single-step Undo.

### 1.5 AI-Native Hardware Workflows (Datasheet-to-Part & Spatial Review)

Build two first-class agent workflows directly on Code Mode, local DRC/ERC, and procedural 3D:
- **Datasheet-to-Part:** Drop a PDF datasheet onto Kelvin or invoke via `kelvin ax` / MCP to extract the pinout table, pin electrical types, and recommended land pattern, producing a verified symbol, footprint, procedural 3D body, and ERC pin-type assertions in one transactional preview.
- **Spatial Hardware Design Review:** One command runs a structured EE audit (power tree, decoupling capacitor proximity, crystal loop area, differential-pair symmetry, thermal relief, silkscreen overlaps) and drops clickable spatial review pins (`kelvin.review.pin(...)`) directly on the schematic and board canvas alongside DRC markers.

### 1.6 `cargo xtask bench-ax` (Eval Harness & Optimization Loop)

Build an automated benchmark harness comparing **Agent + Kelvin (MCP v2 / AXI CLI)** against **Agent + KiCad (`kicad-cli` + `pcbnew` Python)** across 12 realistic multi-step tasks on real corpus boards (not toy prompts):
1. Add decoupling capacitor near IC power pin, place with clearance, and route.
2. Diagnose and fix a cluster of 5 DRC clearance/silkscreen violations.
3. Swap a footprint package and clean up colliding silkscreen/courtyards.
4. Generate perimeter + ground-net stitching vias avoiding keepouts.
5. Audit a power rail across schematic + PCB and report voltage/net mismatches.
6. Route a short differential pair with length matching.
7. Export a verified fab package (Gerbers, drill, BOM, CPL) and inspect rendered layers.
8. Author, test (`kelvin plugin test`), and hot-load a new custom plugin from a natural-language spec.
9. Re-annotate a schematic sheet cleanly and update PCB without breaking placement.
10. Find and fix dangling wires / unconnected pins via ERC feedback.
11. Panelize or duplicate a subcircuit channel with deterministic placement.
12. Inspect a 3D mechanical interference / missing 3D model and export a studio render.

Metrics recorded per task and summarized in `docs/ax/scoreboard.md`: total tokens (schema + prompt + tool outputs), tool calls, wall-clock seconds, and automated pass rate (oracle DRC/ERC + geometric diff assertions). Use transcript failures on dev tasks to refine tool descriptions and primitives, validating on held-out tasks.

---

## Pillar 2: Agent-Built Hot-Reload Plugin System (`crates/plugins`)

### 2.1 Dual Runtime Architecture

- **QuickJS (default runtime):** Embedded in Rust (`rquickjs`, MIT-licensed, ~1 MB footprint, zero external installs on Windows/macOS/Linux, <2 ms startup). Strict sandbox: no filesystem/network unless declared in manifest capabilities; memory and CPU step limits enforced.
- **Warm Persistent Python Worker (opt-in runtime):** Long-lived local worker process over length-prefixed JSON/msgpack IPC for plugins needing `numpy`, `scipy`, or `bpy` (eliminates ~400 ms Python cold start per action). Legacy KiCad Python action plugins continue working through the existing compatibility runner.

### 2.2 Plugin Structure & Dual Surface

Plugins live in `<project>/.kelvin/plugins/<id>/` (committable with the board) or `<config>/kelvin/10.0/plugins/<id>/`:

```toml
# kelvin-plugin.toml
id = "via-stitch"
name = "Via Stitching"
version = "0.1.0"
runtime = "js"          # "js" | "python"
entry = "index.js"
mounts = ["palette", "panel", "mcp"]
permissions = ["board.read", "board.write"]

[[params]]
name = "net"
kind = "net"
default = "GND"

[[params]]
name = "spacing_mm"
kind = "length_mm"
default = 1.5
min = 0.4
max = 10.0
```

- **Declarative porcelain UI:** `[[params]]` auto-generates native Rune controls (inputs, net pickers, layer pickers, sliders, toggles) obeying `docs/design-bar.md`. Plugins can also emit lightweight canvas overlay primitives (guides, halos, preview vias/lines) before commit.
- **Automatic MCP registration:** Any plugin with `mcp` in `mounts` is discoverable via `search` and callable from `execute` / `plugin`. A Python plugin that the user installed and trusted stays runnable by an attached agent under this mount, and since Python has no sandbox, the app's gate on files, network and programs does not cover what its code does by itself.
- **Transactional guarantee:** Every plugin execution runs inside one `Engine` transaction (atomic single-step undo, live ghost preview, KiCad file parity preserved).
- **Hot reload (<50 ms):** File watcher reloads modified manifests and scripts live without restarting Kelvin.
- **Sandboxed verification (`kelvin plugin test <id>`):** Clones the open or fixture board, runs the plugin with test parameters, asserts zero runtime errors, computes exact DRC delta, and writes a before/after PNG comparison strip.

### 2.3 Six Flagship Built-In Plugins

Ship six first-party plugins built on `crates/plugins` to prove the SDK across every real EDA workflow:
1. **Via Stitching:** Perimeter and zone-shielding via stitching with live clearance preview.
2. **One-Paste Part Import & Datasheet-to-Part:** Paste an LCSC ID (`C25804`), MPN (`STM32G431CBU6`), or drop a PDF datasheet to pull/generate symbol + footprint + 3D model + BOM metadata into the project library in one step (addresses KiCad Pains #1, #2, #10).
3. **1-Click Fab Bundle:** Verified JLCPCB, PCBWay, and OSHPark presets producing Gerbers, drills, BOM, CPL (with rotation corrections), and a visual Gerber/3D preflight sheet.
4. **Open in Blender:** Exports `.glb` or `.pcb3d` and opens Blender with a generated studio lighting and camera rig script.
5. **Interactive Assembly BOM (`iBOM`):** Native interactive assembly view and self-contained offline HTML export with part search, pin-1 highlights, layer flip, and soldered checkboxes for hand assembly and bring-up.
6. **Interactive GUI Panelizer:** Visual panel layout tool with V-score lines, mouse-bite tabs, edge rails, fiducials, tooling holes, and mixed-board arrays with live DRC/mechanical preview (addresses KiCad Pain #24 without brittle scripts).

---

## Pillar 3: Studio PBR 3D & Native Blender / glTF Bridge

Preserve KiCad's ported 3D renderer (`crates/render/src/shaders/model3d.wgsl`) behind a **KiCad Classic** mode so every `pcb render` oracle gate remains byte-identical. Make **Kelvin Studio PBR** the default interactive 3D mode.

### 3.1 Real-Time wgpu Studio PBR Pipeline (`crates/render/src/model3d/pbr/`)

- **Board surface baking (GPU pass):** Extend the layer compositor pattern from `crates/app/src/project_manager/plate.rs` to rasterize high-resolution textures per board revision directly from exact KiCad layers:
  - `albedo` (substrate FR-4 + translucent solder mask + silkscreen ink + metal finish)
  - `normal_height` (subtle copper trace relief under solder mask + bevelled edges)
  - `metallic_roughness` (ENIG gold / HASL tin exposed pads, glossy mask, matte silkscreen, brushed bare copper)
- **Fragment Cook-Torrance GGX shader (`model3d_pbr.wgsl`):**
  - Metallic/roughness workflow plus clearcoat lobe for solder mask sheen over copper.
  - Pre-filtered procedural studio softbox environment map (IBL) with selectable presets (Porcelain Studio, Dark Lab, Warm Desk).
  - Screen-space ambient occlusion (SSAO) around component leads and board cutouts, soft ground contact shadow, and ACES Filmic tonemapping.
  - Component 3D models (STEP/VRML/X3D) get smooth normal recalculation and material heuristics (matte IC epoxy, metallic leads, ceramic caps, translucent LEDs).
- **1-Click Studio Capture:** Export transparent high-res PNG hero shots (up to 4K) or smooth 360-degree turntable WebP/MP4 directly from the 3D toolbar.

### 3.2 Native `.glb` (glTF 2.0) & `.pcb3d` Export

- **`crates/engine/src/pcb/export/gltf.rs`:** Writes a single self-contained binary `.glb` containing the board mesh, embedded PBR texture maps (`albedo`, `metallicRoughness`, `normal`), and named component mesh hierarchy. Opens directly in Blender, Three.js, KeyShot, and Apple QuickLook with zero add-ons.
- **`crates/engine/src/pcb/export/pcb3d.rs`:** Writes standard `.pcb3d` archives (stacked VRML + board layer textures + stackup metadata) for users with existing `pcb2blender` Blender scenes.
- Both formats are exposed in the 3D Export dialog, `kelvin pcb export glb|pcb3d`, and `kelvin.export.*` in Code Mode.

### 3.3 Zero-Missing-Parts 3D Model Strategy

Release installers stay lean (~100 MB) without bundling KiCad's multi-gigabyte 3D model pack, yet pressing `3` on any board must look complete out of the box:
- **Local KiCad auto-detection:** Automatically mount an existing local KiCad 3D model directory if installed on the machine.
- **On-demand 3D model caching:** Fetch missing stock KiCad 3D models lazily on demand (with offline-safe caching) and bundle 3D model retrieval inside the One-Paste Part Import plugin.
- **Procedural 3D package synthesis:** When a `.step`/`.wrl` model is still absent, synthesize clean, dimension-accurate PBR meshes (chip passives, SOIC, QFN, QFP, SOT, BGA, pin headers, electrolytic cans) directly from footprint pads, courtyard, fab outline, and value. Missing-model markers remain toggleable in the inspector so engineers still spot unverified mechanical enclosures.

---

## Pillar 4: True 120 FPS Smoothness & Crafted Primitives

### 4.1 Hard Frame-Time & Memory Bars

Target **<8.33 ms CPU + GPU per frame** (120 FPS) on `jetson-agx-thor-baseboard` across discrete GPUs and Apple Silicon, and **<600 MB resting RAM** (down from 1.1-1.5 GB):

1. **Eliminate 35-96 ms edit spikes:** Move net propagation to incremental dirty-region updates and store tracks in chunked/copy-on-write arenas so single deletes, rotates, and undos stay under 4 ms.
2. **Zero-JSON drag frames:** Replace the per-frame courtyard JSON roundtrip in `crates/app` with a direct Rust spatial query over an incremental R-tree (no footprint cloning).
3. **Apple Silicon & Metal profiling:** Add GPU timestamp queries and vsync frame-pacing traces on Metal and DX12; diagnose and eliminate the 26-29 ms `virtual-fill` and post-drag spikes measured on M4.
4. **Fix macOS accessibility tree:** Debug and patch the empty release accessibility tree in `vendor/rune` (`accesskit_macos`) so screen readers, keyboard navigation, and desktop UI automation work reliably.
5. **Memory deduplication:** Drop redundant CPU primitive copies once uploaded, compact the hit index, and share zone triangulation caches across connectivity, DRC, and `BoardScene`.

### 4.2 Crafted Interaction Primitives

Every core editing gesture obeys `docs/design-bar.md` and targets Figma / Linear / Blender 4 tactile craft:

- **Smart canvas guides:** Live alignment lines, equal-spacing ticks, and magnetic snaps when moving footprints or text, rendered in the overlay pass with zero layout cost.
- **Impedance-aware stackup presets & live routing HUD:** Built-in fab stackup presets (JLCPCB 4L/6L, PCBWay, OSHPark) bound to net-class impedance targets (`50 ohm`, `90 ohm USB`, `100 ohm diff`). Pressing `V` to switch layers while routing automatically adjusts trace width and differential gap to hold target impedance. A compact cursor-adjacent HUD displays live trace length, skew, calculated impedance, and layer, paired with soft live clearance halos near obstacle nets.
- **Input physics:** Cursor-anchored smooth pinch-zoom and velocity-carrying inertia pan (disabled under reduced motion).
- **Unified Split View & Live Schematic-to-PCB Sync:** Host Schematic, Board, and Studio 3D side-by-side in one Rune window with instant bidirectional cross-probing. Changing a value, net, or part in the schematic surfaces a live sync badge in the PCB pane (1-click apply or optional auto-sync), plus inline BOM cost/stock status via the Part Import provider, while keeping KiCad's classic Update PCB dialog available.
- **Smart Rubber-Band Schematic Drag:** Optional (default-on in Kelvin mode, toggleable to KiCad classic) orthogonal wire preservation when moving schematic symbols (resolves KiCad Pain #3 while keeping KiCad file compatibility 100% intact).

### 4.3 GPU Visual Git Diff, Review Mode & Multi-Project Workspace

- **Built-in GPU Visual Git Diff & Review Mode (KiCad Pain #23):** Built directly on `crates/engine/src/vcs` and the sub-20 ms wgpu renderer. Compare any two commits, branches, or working-tree edits directly on the canvas (added copper/silk in green, removed in red, moved in amber, plus side-by-side swipe slider), toggle a strict **Read-Only Review Mode** with review pins, and run `kelvin ax diff` to emit annotated visual diff strips for GitHub PRs.
- **Multi-Project Tabbed Workspace (KiCad Pains #19, #20):** Browser-style project tabs in Kelvin's single window so multi-board products (mainboard, carrier, sensor boards) stay open together, with cross-project schematic + routed layout copy-paste that preserves symbol-to-footprint links.

---

## Pillar 5: Ship Readiness, Safety & Live-Window Verification

Feature differentiation only matters if engineers trust Kelvin with real hardware. v0.2 does not ship until the "extreme beta" reliability and distribution gaps are closed:

- **Porcelain & test debt cleanup:** Merge `ui/porcelain` cleanly into `main`, resolve the 24 failing `kelvin-app` tests, and finish the skipped porcelain surfaces (board and schematic tool strips, sheets panel, symbol editor inspector, search pane, footprint list, dialogs audit, and 3D gizmo colors).
- **Data safety & crash recovery:** Verify `crates/app/src/autosave.rs` under forced kills and interrupted writes, add automatic backup-before-first-save when opening an existing KiCad project, and prove zero data loss across undo/redo/save cycles.
- **Real-board live-window dogfooding:** Design a real multi-layer board end-to-end in a live window (blank schematic, part import, layout, routing, DRC, Studio 3D, Gerber export, and intro film playback) on macOS, Windows, and Linux, closing every interactive bug uncovered beyond headless `--snap` strips.
- **Native distribution & trust:** Signed and notarized macOS `.dmg` (no `xattr` workaround), proper Windows installer (`.msi`/NSIS, replacing `Start Kelvin.cmd`), Linux `.AppImage`/`.deb` with bundled/detected `libngspice`, and a quiet in-app update check.

---

## Derived-data cache (`crates/engine/src/cache/`)

Kelvin stores derived data that is slow to compute, the zone fill triangulation of a board (`.ktri`) and a picture of the board canvas (`.kpic`), under the user's cache folder (`kelvin/state/v1`). Design files and outputs do not depend on it: a run with the cache off, cold or warm writes the same bytes (`cargo xtask cache-compare`).

A `.kpic` entry is a picture of the user's board as it was last drawn, as uncompressed pixels: anyone who can read the cache folder can see the board. The app shows it while the same board opens again, only in a window of the same size and scale (a picture drawn by another graphics adapter can show in the first frame, before the adapter is known, and is gone in the second), and never uses it for anything else. It is kept only for an open that the user did not touch.

Trust: the cache folder is trusted at the level of the user's own profile, and a forger with write access there is out of scope. The BLAKE3 trailer is a checksum, not a signature. The bounds check (every vertex inside the box of its source outline; no fill that has an outline wider than a nanometre is left without any triangle) refuses accidents, not a deliberate forger.

Rules:

- The key of a triangulation covers the build, the zone, the layer, every outline point and the `closed` flag.
- The key of a picture covers the build, the project's path, the board, project, local settings, rules and drawing sheet files, the files of the fonts that these name, the look settings, and the date where a text shows it. A project with a text that changes by itself (time of day, version control hash, `now()`, `random()`) gets no picture.
- Kelvin uses a folder only if it carries the cache's marker. Kelvin writes it into its own folder (`kelvin/state/v1`) in any case, and into a folder named by `KELVIN_CACHE_DIR` only if that folder is absent or empty (otherwise it says once that the cache is off). It follows no link below the cache folder. The sweep removes only files that have the cache's names and first bytes, and keeps the folder under 256 MiB. One entry is at most 64 MiB.
- One thread writes, from a channel of one entry; an entry that finds the channel full is dropped. The app holds writes until its first full frame. `kelvin` joins the writer before it exits.
- `--scene`, `--snap`, tests and gates use no cache unless `KELVIN_CACHE_DIR` names a scratch folder (`--snap` without `--scene` uses none at all).

## Phased Rollout & Exit Gates

Each phase ships standalone user value and has hard measurable gates before starting the next:

| Phase | Scope | Exit Gate |
| --- | --- | --- |
| **Phase 1: AX + Code Mode + Plugin Runtime** | `crates/plugins` (QuickJS + warm Python), `crates/engine/src/ax/` (refdes index, TOON, local DRC, spatial queries, review pin API), MCP v2 (~8 tools, revision cache, in-app QuickJS for `--attach` + live `render`), `kelvin ax` CLI + `SKILL.md`, `kelvin plugin test`, and `cargo xtask bench-ax`. | MCP schema tokens <2,500 (>98% reduction vs 650 tools); `render` warm <25 ms; hot-reload <50 ms; attached Code Mode scripts run in-app with zero per-item TCP chatter; `bench-ax` publishes real token/time/pass-rate scoreboard vs KiCad across all 12 tasks. |
| **Phase 2: Studio PBR 3D + Blender Bridge** | `model3d_pbr.wgsl` + GPU board texture baker + studio IBL/SSAO/ACES + 1-click PNG/turntable export; native `.glb` and `.pcb3d` exporters; `Open in Blender` plugin; local KiCad 3D auto-detect + on-demand model cache + procedural 3D package fallback. | 3D viewport runs at >=60 FPS (120 FPS target on M4/RTX) with Studio PBR; boards render cleanly out of the box even with no local KiCad 3D pack; KiCad Classic mode passes all existing 3D oracle PNG gates byte-identical; `.glb` imports cleanly in Blender with full copper relief and materials. |
| **Phase 3: 120 FPS Smoothness + Memory** | Incremental net propagation, chunked tracks, zero-JSON drag courtyard query, RAM deduplication, Metal/DX12 GPU frame-pacing trace, `virtual-fill` fix, `vendor/rune` macOS accessibility fix. | `jetson` edit/drag/pan/zoom p95 <8.33 ms on RTX and M4; resting RAM <600 MB; macOS accessibility tree populated in release bundle; all corpus roundtrip/oracle gates green. |
| **Phase 4: Crafted Primitives, GPU Diff, Workspace & Agent Bar** | Smart canvas guides, impedance-aware stackup presets + auto-width layer switching + routing HUD/halos, Unified Split View + Live Sch-to-PCB Sync + inline BOM/stock, Smart Rubber-Band Schematic Drag, GPU Visual Git Diff + Read-Only Review Mode + `kelvin ax diff`, Multi-Project Tabbed Workspace, and Built-In `Cmd+J` Agent Prompt Bar. | Interactive frame strips pass `docs/design-bar.md` and `design-slop` audit; impedance auto-width verified on 4L/6L stackups; GPU diff renders two commits in <30 ms; `Cmd+J` bar runs a local CLI agent end-to-end with canvas ghost diff; KiCad file roundtrip remains 100% lossless. |
| **Phase 5: Flagship Plugin Suite & AI Hardware Workflows** | Complete all 6 built-in plugins (Via Stitching, One-Paste Part Import + Datasheet-to-Part, 1-Click Fab Bundle, Open in Blender, Interactive Assembly BOM `iBOM`, Interactive GUI Panelizer) plus Spatial Hardware Design Review (`kelvin ax review`). | All 6 flagship plugins pass `kelvin plugin test` with zero DRC regressions and verified visual strips; Datasheet-to-Part generates ERC/DRC-clean library parts; `kelvin ax review` drops actionable spatial canvas pins. |
| **Phase 6: Ship Readiness & Live-Window Verification** | Merge `ui/porcelain`, fix 24 failing app tests, finish remaining porcelain panels/dialogs, crash-recovery stress tests, signed/native macOS/Windows/Linux installers + update check, and real-board live-window dogfooding on all 3 OSes. | 0 failing app/render/engine tests; real multi-layer board completed end-to-end in live windows on macOS, Windows, and Linux; crash-recovery verified; clean first-launch install with no quarantine/SmartScreen hacks. |
