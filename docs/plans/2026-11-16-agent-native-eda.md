# Agent-Native EDA Master Execution Plan

> **For Claude:** REQUIRED SUB-SKILL: Use `executing-plans` to implement task-by-task. Load `ponytail`, `architect`, and `code-deslop` for every coding task. Load `design-engineering` for every UI task.

**Goal:** Ship an open-source (GPL-3.0-or-later) PCB design tool in Rust that reads and writes KiCad files without loss, runs every edit through one typed command API shared by the UI and by agents, and feels faster and calmer than any other EDA tool.

**Architecture:** A headless engine owns the design model, the command log, the checks, the router, and the fab outputs. A wgpu renderer draws boards and schematics to a window or to a PNG. A Rune app hosts that renderer in a compositor slot and adds the chrome. The CLI, the MCP server, and the app are three clients of the same `Engine::apply`.

**Tech Stack:** Rust 1.99, Rune (git, pinned rev), wgpu 30, `kicad-cli` 10 as the test oracle, KiCad 10 source as the porting reference.

---

## How this plan works

This document is the master plan. It fixes the architecture, the order, and the exit gate of each phase.

Only Phase 0 has step-level tasks here. At the start of each later phase, the executor writes `docs/plans/<date>-phase-N-<name>.md` with step-level tasks, using `writing-plans`. A step-level plan for the whole KiCad scope, written today, would be wrong by Phase 2.

Keep `progress.md` at the repository root current after every task.

## Facts verified on 2026-11-16

| Fact | Evidence |
| --- | --- |
| Rune lets an app draw its own wgpu passes inside the UI. A `Compositor` receives the device, queue, encoder, and target view each frame. An `El::effect(mark)` slot reserves a rect in painter order, and `Renderer::draw_with` calls a hook there. | Rune `crates/rune/src/compose.rs:34`, `crates/rune/README.md` section "Compositor hook" |
| Rune headless tooling runs through the same compositor. `--snap out.png`, `--tree tree.json`, and `--script x.json` work on an app that uses a custom compositor. | Same README section |
| Rune has a canvas event path. A handler that only moves a camera calls `tx.live_only()`, and the view does not re-run. | `crates/rune/README.md` section "Canvas handlers" |
| Rune uses wgpu `~30.0.1` and winit `0.30.13`. An app must copy five `[patch.crates-io]` entries (`winit`, `parley_engine`, `wgpu-hal`, `accesskit_windows`, `accesskit_macos`). | `crates/rune/Cargo.toml:88`, `crates/rune/README.md:2433` |
| rune-kit ships buttons, inputs, select, combobox, menu, popover, tooltip, dialog, toast, tabs, tree, table, split view, sidebar, toolbar, search, and a popup list. Its `Kit` token schema has `Palette`, `Elevation`, `Type`, `Radius`, `Motion`, and `Glyphs`. | `crates/rune-kit/src/`, `crates/rune-kit/README.md` |
| Rune commit inspected: `eb5ae6c9f77b1a0051d8e1e5ee936ebea086bb90` on `dev`. | `git rev-parse HEAD` on a shallow clone |
| This machine has Rust 1.99.1. It does not have `kicad-cli`. | `rustc --version`, `which kicad-cli` |
| The repository holds one commit with `README.md` and `assets/icon.svg`. | `git log`, `ls` |

Two facts differ from the handoff:

1. The handoff says projects live under `/Users/hridyaagrawal/honey`. This session runs on Windows in `C:\Users\mukes\.t3\projects\kicadrust`. The plan assumes this repository.
2. Fluid Functionalism is a React and shadcn registry. A Rune app cannot install it. The plan ports its rules and its numbers into the Rune theme (see "Motion").

## Six decisions that buy the speed

1. **Port KiCad, do not reinvent it.** GPL-3 permits a direct translation. The router, the zone filler, the DRC engine, the ERC engine, connectivity, and the plotters are ports of named KiCad source files. Each ported module cites its source file and tag in one header line. Original design effort goes to the model, the command API, the renderer, and the UI.
2. **`kicad-cli` is the test suite.** One harness runs a corpus through both tools and compares the results. This replaces most unit tests. A unit test is added only to pin a bug that the harness found.
3. **Lossless file I/O is the first deliverable.** The parser keeps every byte it does not understand. A re-save of an unmodified file is byte-identical. This gate is cheap to check and it makes "zero switching cost" true from the first release.
4. **One command registry feeds every surface.** Each `Command` variant declares its name, its documentation, its argument schema, and its default key. The command palette, the keybinds, the menus, the CLI subcommands, the MCP tools, the undo history, and the reference docs are generated from that registry. A new feature reaches the human and the agent in the same commit.
5. **The renderer does not depend on Rune.** It depends on wgpu only. The same code draws the window, the agent's PNG, and the CI render.
6. **Every phase ends in a release that is useful alone.** Viewer, then editor, then checker, then fab exporter, then router. A user gains something at each step, and so does a contributor.

## Architecture

### Crates

Start with four crates. Add a crate when a port begins, because each port is large, independent, and assigned to its own worktree.

| Crate | Owns | Depends on | Created in |
| --- | --- | --- | --- |
| `core` | S-expression tree, typed model, geometry, connectivity, `Engine`, `Command`, undo, diff | no GPU, no Rune | Phase 0 |
| `render` | Scene build, wgpu pipelines, camera, PNG output | `core`, wgpu | Phase 0 |
| `app` | Rune shell, canvas host, panels, palette, theme, session socket | `core`, `render`, Rune | Phase 0 |
| `cli` | One binary: subcommands, MCP server, oracle-facing output | `core`, `render` | Phase 0 |
| `checks` | DRC and ERC ports, rule language | `core` | Phase 3 |
| `fab` | Gerber, drill, position, BOM, netlist, plot | `core` | Phase 4 |
| `zones` | Zone fill port | `core` | Phase 5 |
| `route` | Push-and-shove port, differential pairs, tuning | `core` | Phase 5 |

`xtask` holds the oracle harness, the corpus fetch, and the parity report.

### The command API

This interface is the product. The UI calls it. The agent calls it. Nothing else mutates a design.

```rust
impl Engine {
    pub fn open(path: &Path) -> Result<Engine, OpenError>;
    pub fn apply(&mut self, tx: Transaction) -> Result<Applied, Rejected>;
    pub fn undo(&mut self) -> Option<Applied>;
    pub fn redo(&mut self) -> Option<Applied>;
    pub fn query(&self, q: Query) -> Answer;
    pub fn save(&self) -> Result<(), SaveError>;
}

pub struct Transaction { pub label: String, pub author: Author, pub commands: Vec<Command> }
pub struct Applied { pub id: TxId, pub diff: Diff, pub violations: ViolationDelta }
pub enum Author { Human, Agent { name: String } }
```

Rules for this API:

- A `Transaction` applies completely or not at all. `Rejected` names the failed command and the reason.
- `Applied` returns the diff and the change in violations. An agent learns the effect of its edit from the return value and needs no second call.
- Commands are semantic: `Route { net, from, to, width }`, `Place { reference, at, rotation }`, `Connect { a, b }`. No command takes pixel coordinates.
- Coordinates are integer nanometres in a newtype. Identifiers are KiCad UUIDs in a newtype. Layers, nets, and references each have a type.
- `Command`, `Query`, and `Answer` derive serde and a JSON schema. The MCP tool list is that schema.
- The same command sequence on the same file produces the same output bytes.

### Data flow

```
.kicad_pcb / .kicad_sch  ->  lossless tree  ->  typed model  ->  Engine
Human (Rune app) ----\                                              |
Agent (MCP, CLI) -----+--> Transaction --> Engine::apply --> Applied { diff, violations }
                                                                    |
                                    render (wgpu) <-- scene delta --+--> window or PNG
```

## Experience design

The executor loads `design-engineering` first for each UI phase, then `design-taste-frontend` for direction, `emil-design-eng` for motion detail, `gather` for references, and `design-slop` before each release. Every UI change is judged from a `--snap` PNG that the executor opens and reads.

### The look: porcelain (the default since 2026-12-03)

The owner chose the light look "architectural porcelain" on 2026-12-03 ("do this across the whole app now") and set it as the default; the first-run setup and Preferences > Common offer the dark look. `Appearance` in `crates/app/src/theme/colors.rs` holds both; the choice is stored in `kelvin.json` (`appearance.theme`).

- **Surface colour.** Warm porcelain, low chroma, hue 85 in OKLCH. Panels and dialogs are white tiles with a hairline and a soft shadow.
- **Ink before accent.** The primary button is ink on porcelain (`primary`, `primary_ink`). A selected row is a neutral wash. The one accent is copper: focus ring, caret, check marks, toggled tools, the highlighted net.
- **The board is a drawing on a white plate.** The canvas ground is porcelain, the board area is white, Edge.Cuts is ink. Copper layers keep one lightness (0.6): front red, back blue. Silkscreen is ink because white silk does not show on white. Holes show the ground.
- **The sheet is ink on porcelain.** Green wires, blue buses, slate symbol bodies with a faint warm fill.
- **Selection.** The selected items sink towards ink and the remainder dims. On a dark ground they lift towards white. The renderer decides from the luminance of the scene ground.
- **KiCad palettes stay exact.** The layer palettes `KiCad` and `KiCad Classic` draw with KiCad's colours and ground in both looks.

### The look: cold (the dark look)

- **Canvas first.** The board fills the window edge to edge. Panels float above it and collapse. No toolbar rows of 40 icons.
- **Surface colour.** Near-black with a blue cast, low chroma, defined in OKLCH. Three elevation steps. No pure black and no pure white.
- **One accent.** One ice blue. It marks focus, selection, and the primary action. Nothing else uses it.
- **Layer colours.** A designed palette with equal perceived lightness, so that no copper layer is louder than another. A second theme reproduces KiCad's classic colours exactly, for users who read boards by those colours.
- **Type.** Rune's bundled Inter for the interface and its mono face for coordinates, references, and net names. Tabular numerals. Two text colours. No uppercase labels.
- **Selection.** A bright outline and a dimmed remainder. Hover on a pad lights its whole net.

### Motion

The theme crate sets the `Kit` motion tokens to the three Fluid Functionalism tiers, so kit components and custom code use one source.

| Token | Spring | Use |
| --- | --- | --- |
| `FAST` | `Spring::new(0.08, 0.0)` | Hover, focus, tooltip, selection |
| `MODERATE` | `Spring::new(0.16, 0.0)` | Small travel, panels that must land exactly |
| `SLOW` | `Spring::new(0.24, 0.12)` | Dialogs, side panels, camera moves to a target |

Rules ported from Fluid Functionalism:

- An exit is a tween one tier quicker than its enter: 0.06 s, 0.12 s, 0.16 s.
- A list has one hover highlight. It glides between touching rows and it does not blink.
- A label that becomes heavier reserves its width first, so its neighbours do not move.
- Two icons that swap share one cell and crossfade.
- A nested corner radius equals the outer radius minus the inset and the border.
- Motion uses offset, scale, and opacity only. Reduced motion keeps the fades and removes the travel.
- The executor defines no fourth speed. A deliberate exception gets one named constant next to its owner.

Canvas motion:

- Zoom holds the point under the cursor. Pan has inertia. Both run on the camera uniform and re-run no view.
- "Zoom to fit" and "zoom to selection" travel on `SLOW`.
- An agent's trace draws along its path on `MODERATE`. A new violation marker pulses one time.

### Human experience

- **Command palette on `mod+K`.** It lists every command, every net, every component, and every violation. It is the primary interface.
- **KiCad keymap preset.** A KiCad user keeps every hotkey on day one.
- **Live checks.** Clearance halos follow a dragged trace. Violations appear while the user works, not after a batch run.
- **Cross-probe is always on.** Schematic and board share one engine and one process. A selection in one view selects in the other view in the same frame.
- **History scrubber.** The command log is a timeline. The user drags through it and the board follows.
- **Explained errors.** A violation names the rule, the two objects, the measured value, the required value, and one suggested command that fixes it.

### Agent experience

- **Three ways in, one engine.** `cli <command>` for scripts and CI. `cli mcp <project>` for a headless agent. `cli mcp --attach` to drive the session that the user has open in the app.
- **Sight.** `render` returns a PNG of any region, layer set, and zoom, with violation markers and optional net highlights. `query` returns the same content as structured JSON.
- **Feedback in the return value.** Every edit returns its diff and its violation delta.
- **Proposals.** In the app, an agent transaction arrives as a proposal. The canvas shows it as a ghost over the current board. The user accepts or rejects it, as with a pull request. A setting turns on automatic acceptance.
- **Stable identifiers.** A violation, a track, and a pad each keep their identifier across edits, so an agent can refer to them over many turns.
- **Parallel runs.** The engine holds no global state. Many instances run in one CI job.

### Performance targets

These are targets. Phase 1 measures them with `--profile perf` and corrects the numbers with data.

- Pan and zoom at 120 fps on a board with 1,000,000 primitives.
- The largest corpus board opens in less than 500 ms.
- An incremental DRC pass after one move finishes in less than 10 ms.
- Palette results appear in the frame after the keystroke.

The renderer reaches the first target by design. Tracks, arcs, vias, and pads are GPU instances with analytic edges. Zone fills are triangle meshes built once. A pan changes one uniform.

## Verification

Four gates replace a conventional test suite.

1. **Round-trip gate.** Every corpus file re-saves byte-identical. Command: `cargo xtask roundtrip`.
2. **Oracle gate.** Engine output equals `kicad-cli` output on the corpus: DRC JSON, ERC JSON, netlist, Gerber, drill. Command: `cargo xtask oracle <kind>`.
3. **Second-opinion gate for fab output.** A third tool rasterises both Gerber sets, and the harness compares the images. One green check is not accepted for anything a user sends to a fab.
4. **Eye gate.** The executor opens the `--snap` PNG of each changed screen and reads it.

`cargo xtask parity` writes `docs/parity.md`: one row per KiCad feature, with its status and its oracle evidence. That file is the only place that claims parity.

The corpus is KiCad's `demos/` and `qa/data/` directories plus open-source boards added over time.

The KiCad source paths in this plan come from memory of KiCad 9. Each phase plan confirms its paths against `ref/kicad` at the pinned tag before a port starts.

## Phases

Size is relative effort: S, M, L, XL.

### Phase 0: Foundations (S)

Workspace, licence, Rune pin, canvas spike, oracle harness. Step-level tasks are at the end of this document.

**Exit gate:** A Rune window shows 1,000,000 instanced segments drawn by `render` in a compositor slot. `app --snap out.png` writes the same picture. `cargo xtask oracle drc` stores KiCad's DRC JSON for one corpus board.

### Phase 1: Read everything, show everything (L) — release 0.1, the viewer

- `core`: lossless S-expression tree, then the typed model for `.kicad_pcb`, `.kicad_sch`, `.kicad_sym`, `.kicad_mod`, `.kicad_pro`, and the library tables.
- `render`: board and schematic scenes, layer compositing, KiCad stroke font, outline fonts, PNG output.
- `app`: shell, canvas with the camera, layers panel, inspector, palette, search, net highlight, cross-probe, both themes.
- `cli`: `render`, `query`, and a read-only MCP server.

**Exit gate:** Round-trip gate passes on the whole corpus. Board renders match `kicad-cli pcb export svg` by eye on ten corpus boards. Performance targets are measured and recorded.

**Useful alone as:** the fastest KiCad viewer, a render step for CI, and a way for an agent to read a design.

### Phase 2: Edit through commands (L) — release 0.2, the editor

- `core`: `Command`, `Transaction`, undo, redo, diff, connectivity and ratsnest (port of `pcbnew/connectivity/` and `eeschema/connection_graph.cpp`).
- Board editing: select, move, rotate, flip, delete, properties, manual track and via placement without shove, footprint placement, text, graphics, dimensions.
- Schematic editing: place symbol, wire, bus, label, power symbol, hierarchical sheet, annotate, and "update board from schematic".
- `cli`: write commands, MCP write tools, `--attach`.
- `app`: proposals, history scrubber, KiCad keymap preset.

**Exit gate:** A scripted agent session builds a small board from an empty project through MCP only. KiCad opens the saved files with no warning. The netlist equals `kicad-cli sch export netlist`.

### Phase 3: Checks (L) — release 0.3, the checker

- `checks`: DRC port (`pcbnew/drc/`), the `.kicad_dru` rule language, ERC port (`eeschema/erc/`), incremental evaluation over a spatial index.
- `app`: live violations, clearance halos, explained errors with a fix command.
- Decide the polygon library at the start of this phase: a pure-Rust library or Clipper2 through FFI. The criterion is exact agreement with KiCad on clearance results.

**Exit gate:** The violation set equals `kicad-cli pcb drc --format json` and `kicad-cli sch erc --format json` on the corpus. Each remaining difference has a row in `docs/parity.md`.

**Useful alone as:** a headless DRC and ERC step for CI.

### Phase 4: Fab output (M) — release 0.4

- `fab`: Gerber X2, Excellon drill, position file, BOM, netlist formats, SVG and PDF plot, Specctra DSN export and SES import.
- A file that stores its zone fills exports correctly before Phase 5 exists, because KiCad saves filled polygons in the board file.
- DSN and SES give Freerouting interoperation before the native router exists.

**Exit gate:** Oracle gate and second-opinion gate pass for Gerber and drill on the corpus.

### Phase 5: Zones and routing (XL) — release 0.5, full layout

- `zones`: port of `pcbnew/zone_filler.cpp`: clearances, thermal reliefs, island removal, priorities, hatching, teardrops.
- `route`: port of `pcbnew/router/`: walk-around, shove, differential pairs, length tuning.
- `Route` and `Fill` commands for agents. A batch autorouter built on the ported router world comes after interactive routing is correct.

**Exit gate:** Zone fills match KiCad's stored fills on the corpus within a stated tolerance. A routed board passes the Phase 3 DRC and KiCad's own DRC with the same result.

This phase carries the most risk. Verification will take more effort than the code.

### Phase 6: Editors and libraries (L) — release 0.6

Symbol editor, footprint editor, library browser with instant fuzzy search and previews, design blocks, a 3D viewer that loads the models KiCad libraries reference.

### Phase 7: The long tail of parity (XL, open-ended)

SPICE simulation through ngspice, importers (Eagle, Altium, EasyEDA, others), Gerber viewer, calculators, drawing-sheet editor, STEP export, IPC-2581 and ODB++, compatibility with KiCad's IPC API, scripting. The order follows `docs/parity.md` sorted by user demand.

## Parallel work

Phases 0 and 1 run in one session, because they set the contract.

After the Phase 2 command API lands, four streams run in separate worktrees:

| Stream | Scope | Runs on |
| --- | --- | --- |
| A | `checks`, then `zones`, then `route` | Main session |
| B | `fab` outputs | Delegate |
| C | `app` panels, palette, themes, motion | Delegate |
| D | Schematic editor | Delegate |

Streams B, C, and D only add `Command` variants and read the model, so they do not collide with stream A. Each delegate gets this plan, its phase plan, and the crate boundary table.

## Risks

| Risk | Response |
| --- | --- |
| Rune changes under the project. | Pin one rev. Bump on purpose, with the five patch entries, and re-run the eye gate. `core`, `render`, and `cli` never import Rune. |
| The effect slot costs more than expected at 1,000,000 primitives. | Phase 0 measures it first. The fallback is to draw the board in the compositor before `Frame::draw_ui`, with no slot. |
| A port drifts from KiCad's behaviour. | The oracle gate fails on drift. Each port keeps KiCad's function names where practical, so a diff against upstream stays readable. |
| "Full parity" has no end. | `docs/parity.md` defines the scope. Each release is useful without the next one. |
| The name contains "KiCad", which is a trademark of the KiCad project. | The crate names carry no product name. The user picks a name before the first public release. |

## Decisions for the user

Work does not wait for these. Each has a default.

| Question | Default |
| --- | --- |
| Product name | Keep `kicadrust` as a private working name only. |
| Repository location | This repository. |
| KiCad version | KiCad 10 file formats, pinned to the exact tag that `kicad-cli version` reports. |
| Delegates for streams B, C, and D | Claude Sonnet 5.5 through `delegate_task`, per the global rule. |
| In-app agent panel | Phase 2 ships `--attach` for external agents. A built-in chat panel is a Phase 6 decision. |

## Scope estimate

Phases 0 to 4 fit the budget of two to three weekly limits: a viewer, an editor, a checker, and a fab exporter that agents can drive. Phase 5 fits only if the oracle gates pass early. Phases 6 and 7 go past that budget. This estimate rests on judgment, with no measurement behind it yet. Phase 1 will give the first real rate.

---

## Phase 0 tasks

### Task 0.1: Workspace

**Files:** Create `Cargo.toml`, `rust-toolchain.toml`, `LICENSE`, `.gitignore`, `crates/core/`, `crates/render/`, `crates/app/`, `crates/cli/`, `xtask/`.

**Step 1:** Create a Cargo workspace with the five members. Set `license = "GPL-3.0-or-later"` in `[workspace.package]`.
**Step 2:** Add the GPL-3.0 text as `LICENSE`.
**Step 3:** Ignore `target/`, `ref/`, and `corpus/cache/` in `.gitignore`.
**Step 4:** Run `cargo check --workspace`. Expected: it finishes with no error.

### Task 0.2: Pin Rune

**Files:** Modify `Cargo.toml`, `crates/app/Cargo.toml`. Create `crates/app/src/main.rs`.

**Step 1:** Add `rune` and `rune-kit` as git dependencies at rev `eb5ae6c9f77b1a0051d8e1e5ee936ebea086bb90`, or at the newest `dev` rev on the day of execution.
**Step 2:** Copy the five `[patch.crates-io]` entries from Rune's `crates/rune/README.md:2442` into the workspace root, at the same rev.
**Step 3:** Port `examples/hello` into `crates/app/src/main.rs`.
**Step 4:** Run `cargo run -p app -- --snap target/hello.png`. Expected: a PNG exists. Open it and confirm that it shows the hello view.

### Task 0.3: Canvas spike

**Files:** Create `crates/render/src/lib.rs`, `crates/render/src/segments.wgsl`. Modify `crates/app/src/main.rs`.

**Step 1:** In `render`, write one instanced pipeline that draws round-capped segments with analytic edges. Its inputs are an instance buffer and a camera uniform. It takes a `wgpu::Device`, a `wgpu::RenderPass`, and a target format. It imports nothing from Rune.
**Step 2:** In `app`, switch to `rune::run_with(spec, compositor)`. Put one `El::effect(1)` slot behind a floating panel. In the compositor, call `Renderer::draw_with` and draw the `render` pipeline in the hook.
**Step 3:** Fill the instance buffer with 1,000,000 seeded random segments.
**Step 4:** Wire wheel, drag, and magnify handlers to the camera. Each handler calls `tx.live_only()`.
**Step 5:** Run `cargo run -p app --profile perf`. Pan and zoom. Record the frame time in `progress.md`.
**Step 6:** Run `cargo run -p app -- --snap target/canvas.png`. Open the PNG. Expected: the segments appear under the panel, clipped to the slot.

If step 5 misses 120 fps, test the fallback in the risk table before Phase 1 starts.

### Task 0.4: Oracle harness

**Files:** Create `xtask/src/main.rs`, `corpus/README.md`.

**Step 1:** Install KiCad 10 with `winget install KiCad.KiCad`. Ask the user first, because this installs software on their machine.
**Step 2:** Run `kicad-cli version`. Record the version in `corpus/README.md`.
**Step 3:** Clone the KiCad source at the matching tag into `ref/kicad` with `git clone --depth 1 --branch <tag> https://gitlab.com/kicad/code/kicad ref/kicad`.
**Step 4:** Write `cargo xtask corpus`. It copies `ref/kicad/demos` and `ref/kicad/qa/data` board and schematic files into `corpus/cache/`.
**Step 5:** Write `cargo xtask oracle drc`. For each board, it runs `kicad-cli pcb drc --format json` and stores the result under `corpus/expected/drc/`.
**Step 6:** Run `cargo xtask oracle drc`. Expected: one JSON file per corpus board.

### Task 0.5: Record the state

**Step 1:** Update `progress.md` with the measured frame time, the Rune rev, the KiCad tag, and the corpus size.
**Step 2:** Write `docs/plans/<date>-phase-1-viewer.md` with step-level tasks.
