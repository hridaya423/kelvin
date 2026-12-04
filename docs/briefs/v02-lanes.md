# v0.2 lane tasks

Each lane reads `docs/briefs/v02.md` first. Worktree `/Users/hridyaagrawal/Honey/kelvin-wt/<lane>`, branch `lane/<lane>`, build through `~/kelvin-build/lane-cargo <lane> ...`.

## ax: AX facade, MCP v2, `kelvin ax` (spec 1.1 to 1.4, 1.6 later)

Paths: `crates/engine/src/ax/` (new), `crates/cli/src/` (`mcp.rs`, `session.rs`, `render.rs`, new files), the render path of `crates/app/src/shell/attach.rs`.

1. Baseline first: count the bytes and tokens (bytes / 4) of `tools/list` today, and the reply size of five typical agent reads on `pic_programmer` and `jetson` (summary, the parts near U1, one net, the DRC result, a render). Record them in the progress file.
2. `kelvin_engine::ax`: one facade over `Engine`. Semantic names both ways (`R1`, pad `U3.14`, net `+3V3`, layer `F.Cu`, sheet path for the schematic; UUIDs only on request). `summary` (outline size in mm, layer stack, counts of parts, nets, unrouted connections, DRC and ERC totals by rule, `next` hints). `find` (kind, reference glob, value, net, layer, within a distance of a part or point, inside a box; fields selection; limit with "showing N of M"). `near(target, radius_mm)`. Region DRC: the existing DRC on the items of a box or a set of parts, the target is under 50 ms on a small region of jetson; measure it. Actionable errors `{error, target, cause, hint}`. A TOON encoder (read the format at https://github.com/toon-format/toon and https://axi.md; tabular arrays `name[N]{a,b,c}:` with one row per item) used for list output.
3. MCP v2 default surface, under 2,500 tokens for `tools/list`: `search` (keyword search over the facade's API reference and the 650 engine commands and queries, returning the matching signatures and argument schemas only), `summary`, `find`, `check` (DRC/ERC full or by region, grouped by rule with nearby items and a hint), `render` (crop to a part, net, violation or box; `annotate` refs, nets, drc, ratsnest), `edit` (the batch of engine commands with semantic names accepted in place of UUIDs, `preview: true` for a dry run, one undo step), `open`, `save`, `undo`. The plugins lane adds `execute` (JS Code Mode) and `plugin` through a small registration hook that you provide (`crates/cli/src/session.rs` gets a function list that another module can extend). `kelvin mcp --full-tools` keeps the old flat list unchanged.
4. Output: stop sending each result twice (`content` text and `structuredContent`). Decide from the MCP specification (2025-06-18) and what Claude Code gives the model which one carries the data, and write the decision with its source in the progress file. Tables go out as TOON by default, JSON on `format: "json"`.
5. A session cache keyed by `Engine::revision()`: connectivity, the board scene for `render`, the refdes index. Measure `render` cold and warm on jetson (target warm under 25 ms for a cropped render).
6. `--attach`: `render` works against the live app (the app renders its current design over port 47913); the attached tool list is the v2 list.
7. `kelvin ax`: the same facade as shell commands for terminal agents: `kelvin ax` (state of the project in the current folder or `--project`), `ax summary|find|inspect <name>|check|render`, TOON out, `next` hints, exit code 2 on a bad flag, truncation hints. `kelvin ax setup --print` prints a `SKILL.md` and the MCP registration lines for Claude Code, Codex, Cursor; `--install <client>` writes them only when asked.
8. Prove it in a real stdio session (a script that speaks JSON-RPC to `kelvin mcp`) on jetson: tools/list size, five agent tasks and their total reply bytes before and after.

Land the facade (item 2) first and commit it early: the plugins lane builds its `kelvin.*` JS API on it.

## plugins: QuickJS Code Mode and the plugin runtime (spec 1.1 `execute`/`search`, 2.1, 2.2)

Paths: `crates/plugins/` (new crate `kelvin-plugins`), `crates/cli/src/codemode.rs` and `crates/cli/src/plugin.rs` (new), the smallest registration edits in `crates/cli/src/session.rs` and `main.rs`; the app side in `crates/app/src/shell/plugins/` (new) later in the lane.

1. Embed QuickJS with `rquickjs` (MIT). Sandbox: no file system, no network, no timers that outlive the call, a memory limit, an interrupt handler with a CPU-time budget (default 5 s), captured `console.log`. Measure cold start of a context and of a 10-line script.
2. The `kelvin` JS API over the engine: `kelvin.query(name, args)`, `kelvin.items(filter)`, `kelvin.apply(calls, {preview})` (one transaction, one undo step), unit helpers (`mm()`, `mil()`), and the AX facade of the ax lane (`kelvin.find`, `kelvin.near`, `kelvin.drc.local`, `kelvin.summary`) as soon as the orchestrator merges it into `v02` (`git merge v02`). A TypeScript declaration file of the whole API (`crates/plugins/kelvin.d.ts`) is the reference that `search` returns pieces of.
3. MCP: `execute` (run a script against the open design, return its value as TOON or JSON, logs, the diff if it applied edits; `preview: true` returns the diff without applying) and `plugin` (`list`, `scaffold`, `test`, `run`, `reload`). Register them through the hook of the ax lane; until it exists, add them to `tools()` with the smallest edit.
4. Plugins: `kelvin-plugin.toml` (id, name, version, runtime js|python, entry, mounts palette|panel|mcp, permissions, `[[params]]` with kinds net, layer, length_mm, int, bool, choice, string, ref). Discovery in `<project>/.kelvin/plugins/<id>/` and `<config>/kelvin/10.0/plugins/<id>/`. Hot reload on a change of the manifest or the script; measure it (target under 50 ms). Every run is one engine transaction.
5. `kelvin plugin test <dir> --board <file> [--param k=v]`: runs on a copy, reports errors, the DRC delta (counts by rule before and after), and writes a before/after PNG strip.
6. The warm Python runtime: one long-lived worker per plugin directory, length-prefixed JSON over stdio, the same `kelvin` API proxied; measure the first and the second call.
7. Two example plugins in `crates/plugins/examples/` that pass `plugin test` on a corpus board: via stitching around the board edge for a chosen net, and "align selected parts to a grid".
8. App, after 1 to 7 work: plugins appear in the command palette; a plugin's `[[params]]` give a form in the side panel built from the existing inspector widgets and theme tokens; a run arrives as the existing pending proposal (ghost) that the user accepts or rejects; the app reloads changed plugins. Snapshots judged by eye.

## studio3d: Studio PBR 3D (spec 3.1)

Paths: `crates/render/src/model3d/pbr/` (new), `crates/render/src/shaders/` (new files), the mode switch and capture commands in `crates/app/src/viewer3d/`. Do not change the classic path (`model3d.wgsl`, `render_3d_opengl.rs`) or the output of `kelvin pcb render`: the 3D oracle gates must stay byte-identical. A `--studio` flag may add the new look to the CLI.

1. Read the existing 3D path first (`crates/render/src/model3d/`, `crates/app/src/viewer3d/`) and write in the progress file how the board, layers and models reach the GPU today.
2. Board surface: bake per board revision on the GPU, from the exact layer geometry the 3D view already builds: albedo (FR-4, mask colour over copper, silkscreen), a height or normal map for copper under the mask, metallic and roughness (ENIG gold or HASL tin on exposed pads, glossy mask, matte silkscreen). Resolution follows board size with a cap; measure bake time on jetson.
3. Shading: per-fragment Cook-Torrance GGX, metallic/roughness, a clearcoat lobe for the mask, image-based light from a procedural studio environment (soft boxes) pre-filtered once, three presets (porcelain studio, dark lab, warm desk), SSAO, a soft ground contact shadow, ACES filmic tonemapping, MSAA or an equivalent edge quality. Component models get smooth normals and material guesses (epoxy bodies matte, leads metallic, ceramic, LEDs).
4. The app: "Studio" is the default 3D look, "KiCad Classic" one click away; the switch is instant. A capture command writes a transparent PNG up to 4K and a turntable as a PNG frame sequence (and an MP4 when `ffmpeg` is on the PATH).
5. Frame time: 60 fps or better on jetson at 2880x1800 on this Mac (measure with `--trace`).
6. Judge it like a product shot: snapshots of pic_programmer, video, jetson and a small board from three angles, in each preset, close-ups of pads, mask over copper and silkscreen. Compare with the classic look and with what a pcb2blender render looks like (find reference images online). Fix what looks fake.

## export3d: glTF/.pcb3d export, procedural 3D packages, model discovery (spec 3.2, 3.3)

Paths: `crates/render/src/export/` (new), `crates/render/src/model3d/synth/` (new), one hook call where the 3D scene meets a missing model, the command in `crates/cli/src/`, model path discovery in the engine's 3D path resolver.

1. `kelvin pcb export glb <board> -o out.glb`: one self-contained binary glTF 2.0 file. Board body with its real outline and holes, copper, mask, silkscreen and paste as their own meshes or textured surfaces with PBR materials (metallicFactor/roughnessFactor; mask with alpha or a clearcoat extension), each footprint a named node (`R1`, `U3`) holding its 3D model meshes (from STEP, VRML, the models the 3D view already loads) with its transform. Y-up, metres. Validate with the Khronos glTF validator (`npx gltf-validator` or the web validator), import into Blender headless (`blender -b --python-expr` if Blender is installed; install it with Homebrew only if it is missing and the disk allows) and render one frame to prove it.
2. `kelvin pcb export pcb3d`: the archive format of pcb2blender (read its source on GitHub for the exact layout), so a pcb2blender importer opens it.
3. Procedural packages: when a footprint has no model file or the file is missing, synthesize a dimension-accurate body from the footprint (pads, courtyard, fab outline, the footprint name and the value): chip resistors and capacitors (body colour by kind), SOT, SOIC/SSOP/TSSOP with gull-wing leads, QFN/DFN, QFP, BGA balls, pin headers, through-hole electrolytic cans, crystals, SMA diodes, LEDs. The 3D view and both exporters use them. A per-model "synthesized" mark stays visible in the inspector.
4. Model discovery: find an installed KiCad's 3D model folder (macOS, Windows, Linux default paths and `KICAD*_3DMODEL_DIR`) and use it when the configured one is missing.
5. Prove on pic_programmer, video and jetson: file sizes, export times, validator output, a Blender render or a headless 3D snapshot with synthesized parts, judged by eye.

## smooth: 120 fps and memory (spec 4.1)

Paths: wherever the measured cost is (engine connectivity, `crates/app/src/canvas/`, `crates/render`), with the smallest change that removes it.

1. Measure first, on this Mac, on jetson: pan, zoom, drag of a part, delete, undo, rotate, layer toggle, route a short track; frame CPU p50/p95/max with `--trace` and scripts; memory at rest after open. Read `docs/speed/ranked.md` and `docs/speed/scoreboard-app.md` for what was done; do not redo it.
2. Rank the costs by the user's frequency of the gesture and fix from the top. Known candidates: net propagation after an edit (5 to 51 ms), the track list cloned on delete, the 26 to 29 ms frames after a drag ends and on `virtual-fill`, memory at rest 1.1 to 1.5 GB (duplicate CPU copies of scene primitives, hit index, triangulations).
3. Targets on jetson: every gesture frame p95 under 8.33 ms, no frame over 16.7 ms in the scripts, memory at rest under 800 MB. Where a target is out of reach, prove the floor with a measurement.
4. GPU time on Metal: timestamp queries per pass where wgpu offers them on this adapter; report the GPU time of the frames above.
5. Each fix keeps the scene bytes and the engine results identical (the existing tests of the touched area, plus a before/after comparison you write down).

## craft: crafted canvas primitives (spec 4.2, without split view and stackup)

Paths: `crates/app/src/canvas/`, the PCB and schematic interactive tools in `crates/app`, overlay drawing in `crates/render` if needed.

1. Moving footprints (and text): live alignment guides to the edges and centres of nearby parts and the board outline, equal-spacing marks, a magnetic snap with a small threshold in screen pixels, shown before release. Off with a modifier key. No change to where KiCad's grid snap puts a part when no guide applies.
2. Input physics: zoom holds the point under the cursor for wheel and trackpad pinch; pan carries its velocity after release with a short decay; both off under reduced motion. Check what exists first.
3. Routing HUD: next to the cursor while routing, the track length so far, width, layer, and the impedance of the track from the board stackup (reuse the ported transmission-line calculator); a soft clearance halo around the routed track and near obstacles. Theme tokens only.
4. Schematic rubber-band move: moving a symbol keeps its wires attached with orthogonal segments (KiCad's drag behaviour) by default in Kelvin, a setting brings back KiCad's plain move; the files written stay KiCad's.
5. Each primitive: `--script` frame strips at 60 fps showing it, judged by eye; frame CPU from `--trace`; a test of the geometry (where the guide snaps, which wires follow).

## ship: test debt, data safety, accessibility, porcelain surfaces (spec part of Pillar 5)

Paths: `crates/app` (the failing tests' areas, `autosave.rs`, the named surfaces), `vendor/rune` for accessibility.

1. The 24 failing `kelvin-app` tests (list: `~/kelvin-build/porcelain-failed-now.txt`): fix the cause of each, or prove a test asserts old behaviour that the user changed and update it with the reason. Target 0 failing.
2. Data safety: prove autosave and recovery under a killed process (kill -9 during an edit and during a save) and an interrupted write; make every save atomic (write to a temporary file, then rename) if it is not; keep a backup of an existing KiCad project's files before Kelvin first saves over them (KiCad's own backup setting where it exists). A test for each.
3. macOS accessibility: the release build gives an empty accessibility tree to automation tools. Find the cause in `vendor/rune` (accesskit) and fix it; prove it with the accessibility tree of a headless or packaged run (`accessibility_tree` dump or `--chrome`), not on this screen.
4. The porcelain surfaces skipped so far: the board and schematic tool strips, the sheets panel, the symbol editor inspector, the search pane, the footprint list, the 3D navigation gizmo colours. Each to `docs/design-bar.md`, snapshots judged by eye.
5. A quiet update check: on start, at most once a day, a background request for the latest GitHub release of `hridaya423/kelvin`, a small notice when a newer one exists, off in preferences, no request under `KELVIN_OFFLINE=1`.

## fab: fab bundle, interactive BOM, via stitching, stackup presets (spec 2.3 items 1, 3, 5 and 4.2 stackup)

Paths: `crates/engine/src/fab/` (new), engine commands for via stitching, `crates/cli/src/` new subcommands.

1. `kelvin pcb fab <board> --preset jlcpcb|pcbway|oshpark -o dir`: Gerbers, drill files, BOM and CPL in each house's documented format (read their current pages), JLCPCB rotation corrections for common footprints (the table the community keeps, cited), a zip, and a preflight sheet PNG (each layer rendered). Use the existing ported plotters; the Gerber and drill bytes equal what `kicad-cli` writes with the same options (check with the oracle on two boards).
2. `kelvin pcb ibom <board> -o bom.html`: one self-contained offline HTML file, an interactive assembly BOM (front/back views drawn from the board's real pads and silkscreen, grouped BOM rows, search, highlight on hover, pin-1 marks, checkboxes kept in local storage). Your own code; light, fast on jetson (measure the file size and open time).
3. Via stitching as engine commands (one transaction): along the board edge or a zone outline for a net, with spacing, offset, via size from the net class, skipping places that break clearance (check with the region DRC once the ax lane lands it, else the existing DRC). Undo restores the board.
4. Stackup presets: JLCPCB 2/4/6-layer, PCBWay, OSHPark 2/4-layer stackups (thickness, dielectric constants, copper weights from their published pages, cited) as data, applied through the existing board setup model; the width for 50 ohm single and 90/100 ohm differential per layer computed with the ported transmission-line calculator and listed.
5. Prove each on corpus boards: file lists, the oracle comparison, the HTML opened headless in a browser (a screenshot judged by eye), stitched via counts and a DRC run before and after.

## diff: visual diff and review mode (spec 4.3, first bullet; `kelvin ax diff`)

Builds on the Windows PC through `~/kelvin-build/pc-sh diff '<cmd>'`. Paths: `crates/engine/src/vcs/` (new diff module beside the port), a diff overlay in `crates/render`, the compare view in `crates/app/src/vcs/`, `kelvin pcb diff` in `crates/cli`.

1. An item-level diff of two versions of a board and of a schematic: working tree against a commit, two commits, or two files. Items match by UUID; each is added, removed, moved (with the offset and rotation), or changed (with the changed properties named). Read the existing `crates/engine/src/vcs` (git through the ported code) first and reuse it to read a file at a commit.
2. A canvas overlay: added copper and silkscreen tinted green, removed red, moved amber with a motion arrow, changed outlined; a swipe slider between the two versions; next/previous change keys that frame the change. Colours from theme tokens. Measure: switching two built versions under 30 ms on jetson.
3. Review mode: read-only, with review pins that anyone can place on the canvas (a note, a position, an author), kept in a sidecar file next to the project that Kelvin writes and KiCad ignores; pins list in a panel; an agent can add pins through the engine.
4. `kelvin pcb diff <a> <b> -o out.png` and the schematic equivalent: an annotated PNG strip (whole board plus one crop per change cluster) and a compact text summary of the changes for a pull request comment.
5. Prove it on a corpus board with real edits (move parts, delete a track, change a value): the strips judged by eye, the summary read, the timing.

## parts: one-paste part import and part creation (spec 2.3 item 2, 1.5 datasheet-to-part)

Builds on the Windows PC through `~/kelvin-build/pc-sh parts '<cmd>'`. Paths: `crates/engine/src/parts/` (new), CLI commands, an import surface in the app (the symbol chooser and the footprint chooser get a "paste an LCSC number" row).

1. Import by LCSC number (`C25804`): fetch the part's symbol, footprint, 3D model and data (MPN, manufacturer, package, datasheet URL, stock, price) from the public JLCPCB/LCSC/EasyEDA endpoints (read how the open-source importers do it, for example easyeda2kicad, then write your own converter: that project is AGPL, copy no code), convert to a KiCad symbol and footprint (exact pin numbers, names, electrical types; pads, courtyard, fab and silkscreen layers; the 3D model as STEP or WRL), and add them to a project library (`<project>/libs/kelvin-parts.kicad_sym` and `.pretty`, registered in the project's library tables). Fields LCSC, MPN, Manufacturer on the symbol. Runs only on the user's action, caches the responses, and fails with a clear message offline.
2. Search by MPN or keyword returning a short list (number, MPN, package, stock, price) to pick from.
3. Part from a spec: `kelvin lib create-part --spec part.json` builds a symbol (pins grouped by function, power pins top/bottom, KiCad's library conventions) and an IPC-7351 footprint from package parameters (SOIC, QFN, QFP, SOT, chip, BGA), the target of an agent that reads a datasheet. Both pass the existing symbol and footprint checkers.
4. Tests run offline on recorded responses for 5 parts (a resistor, an MCU in QFN, a connector, a SOT-23 transistor, an LED); a real-network run on those 5 is recorded in the progress file.
5. Prove each part opens in the symbol and footprint editors (headless snapshots judged by eye) and places on a board.
