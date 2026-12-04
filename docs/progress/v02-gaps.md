# v0.2 lane `gaps`

Branch `lane/gaps`, worktree `/Users/hridyaagrawal/Honey/kelvin-wt/gaps`, build dir `~/kelvin-build/target-gaps` (Mac) and `D:/kelvin/build/target-v02-gaps` (PC through `pc-sh gaps`), scratch `~/kelvin-build/tmp-gaps`.

Scope: the spec items no lane covered: (1) on-demand 3D model cache (spec 3.3), (2) impedance targets and auto-width on layer switch (spec 4.2), (3) the Phase 3 performance items that `smooth` did not do, (4) the turntable capture from the app button.

## The user's tasks (design bar section 5)

- Missing 3D models: anyone who opens a board whose models are not installed (Kelvin ships without KiCad's 3D pack). Once per board and machine. Shortest path: the 3D view already shows the "N synthesized 3D parts" pill; beside it one button "Get 42 models"; one press, progress in the button, press again to stop; the stand-ins turn into the real models when it ends. Keyboard: palette command "Get missing 3D models from KiCad's library". The cache size and a delete button are in Preferences > Maintenance. Offline: the button reads "Offline. Try again"; the stand-ins stay.
- Controlled impedance: a board designer with USB, Ethernet or RF nets, a few times per project. Shortest path: pick the board house stackup (`board_stackup.apply_preset`, fab lane), then bind net classes to targets in one command (`board_stackup.impedance_targets` or `kelvin pcb stackup --impedance`); routing then takes the right width on each layer, also after `V`.

## Decisions

- Item 1, source: KiCad's official model repository `gitlab.com/kicad/libraries/kicad-packages3D`, tag `10.0.8` (the port's version), through the GitLab files API (`/repository/files/<path>/raw?ref=10.0.8`). Its reply carries `x-gitlab-content-sha256` and `x-gitlab-size`; a file is kept only when its SHA-256 and size match those and it loads as a 3D model with at least one mesh (written as `<name>.kelvin-part.<pid>.<ext>`, loaded, then renamed). A server that sends no checksum fails.
- Item 1, what is fetched: exactly the models the board names that do not resolve. A library reference (`${KICADn_3DMODEL_DIR}/Lib.3dshapes/X`) is fetched at that path (a missing `.wrl` falls back to the `.step` of the same name, as `discovery::locate` does). A reference outside KiCad's library (jetson's `${ANT3DMDL}/R_0402_1005Metric.step`) is matched by exact file name to the stock footprint of that name in the installed stock footprint libraries (`<stem>.kicad_mod` whose model has the same stem); no fuzzy match.
- Item 1, where: `<user cache>/kelvin/10.0/3d/stock/<Lib>.3dshapes/<file>` plus `stock.tsv` (file, SHA-256, size; and the name matches). `ModelCache::with_installed_libraries` adds that folder to the installed libraries and the name matches to the resolver, so only Kelvin's own surfaces (Studio, Classic with "Fill in missing models", `pcb render --studio`, glb, pcb3d) see the models; KiCad's ported commands and the board file never change.
- Item 1, the offer appears only when "Fill in missing models" is on (always in Studio), because only then do fetched models show.
- Item 2, the KiCad rule after the first segment: the ported `LINE_PLACER::UpdateSizes` changes the head's width only when the width is explicit (`!m_UseConnectedTrackWidth || m_TempOverrideTrackWidth`) or nothing is placed yet. KiCad's default "Automatically select track width" (`auto_track_width` in the `.kicad_prl`, default on) keeps the connected width after a via placed mid-route. Kelvin keeps that exactly (no deviation): a layer switch before the first segment takes the new layer's width in both settings, and a via mid-route takes it when the user turns automatic width off (toolbar toggle, `pcbnew.EditorControl.autoTrackWidth`). Both are pinned by tests, and so is the default case keeping the connected width.
- Item 2: KiCad 10 already binds net classes to tuning profiles with a width per layer, turns them into implicit DRC width rules, and the ported `update_sizes_after_router_event` takes the new layer's width on a layer switch. Kelvin adds the missing step beside the port: one command writes the profiles from impedance targets (widths solved by KiCad's tuning profile calculator on the board's stackup) and binds the classes. A class with its own track width (diff pair width for a differential target), other than Default, keeps it and is reported as kept: the user's own width wins.

## Item 1: evidence (on-demand 3D model cache)

- Engine tests (PC, `cargo test -p kelvin-engine --lib -- stock::`): 3 of 3 pass. A local server (no network) serves the fixture cube with GitLab's headers: the good file and a `.wrl` reference that falls back to `.step` are kept; a tampered body (checksum), a body that is not a 3D model, and a 404 are refused with their reason; no `.kelvin-part.` file is left; progress ends at 5 of 5; the board then resolves the model through the cache while KiCad's own resolution without the cache is unchanged; a second run counts 2 present; size and clear work. Offline (`forbid_network`) the fetch writes nothing and reports offline. Name matching: a private `${ANT3DMDL}/R_0402_1005Metric.step` finds `Resistor_SMD.3dshapes/R_0402_1005Metric.step` through the stock footprint of that name; URL encoding checked.
- Plan on jetson (`kelvin pcb models jetson-agx-thor-baseboard.kicad_pcb`, PC): 15 stock models missing for 826 parts; 185 references (52 file names) match no stock model and keep their stand-ins.
- Real fetch, by hand, PC, 2026-12-04 18:26, `KICAD10_3DMODEL_DIR` pointed at an empty folder (a machine without KiCad's 3D pack) and `KICAD_CACHE_HOME` at a scratch folder: `--fetch` fetched 12 models, 0.7 MB, in 2.3 s (7.3 s wall for the command with the board load). Each of the 12 is byte-identical (SHA-256) to KiCad 10.0.8's installed copy under `D:/KiCad/share/kicad/3dmodels`. With the PC's (partial) KiCad install visible, the same command reports "0 fetched, 12 already on this machine" and writes only the name list.
- Three references are refused with "not in KiCad's model library 10.0.8": `Package_TO_SOT_SMD.3dshapes/SOT-523.step`, `Package_SO.3dshapes/Vishay_PowerPAK_1212-8_Single.step`, `Package_DFN_QFN.3dshapes/VQFN-16-1EP_3x3mm_P0.5mm_EP1.68x1.68mm.step`. Checked by hand: GitLab answers 404 for them (and for `SOT-523.wrl`) at tag 10.0.8, and the Mac's full KiCad 10 install has no `SOT-523` model either, although KiCad's stock `SOT-523.kicad_mod` names it. A KiCad library gap, not a Kelvin fault.
- Studio render, jetson, porcelain, `--rotate -50,0,25 --zoom 4`, 1600x1000, PC RTX: before the fetch 1,002 synthesized parts, after 209. Judged: after the fetch the 0805 and 0402 capacitors and resistors are KiCad's models (ceramic body with nickel end caps, the copper pads visible around them) where the stand-ins were boxes over the pads; U22, U60, U66 are SOT-23-8 with gull-wing leads. ICs without a stock model (U71, U80, U1) keep their stand-ins. Files: `~/kelvin-build/tmp-gaps/evidence/studio-{before,after}-{close,top}.png`.

## Item 3: what was already done, and by whom

Checked against the code of `v02` at this lane's base and against `lane/smooth` (`docs/progress/v02-smooth.md` there; not merged into `v02` when this lane started).

| Spec item (Phase 3) | State | Evidence |
| --- | --- | --- |
| Incremental net propagation | Done in the engine before v0.2 (KiCad's dirty-net propagation, ported) | `core/edit_speed_tests.rs`: `the_incremental_net_propagation_equals_a_full_propagation_on_jetson` and the corpus variant compare it with a full propagation after each edit, undo and redo |
| Zero-JSON drag courtyard query | Done (A11 `speed/drag`, 157 ms to 0.9 ms per frame) | `Engine::courtyard_conflicts` calls `pcb_courtyard_conflicts::moving_conflicts` directly (no JSON); it keeps a cached board and rule state per revision, clones a footprint only when it is first displaced, and moves the dragged ones by the offset delta; `the_courtyard_shades_of_a_drag_on_jetson_equal_those_of_a_fresh_cache` pins it |
| Edit spikes on the UI thread | Done by smooth: delete, undo, rotate on jetson have main-thread p95 2.4 to 2.3 ms; connectivity (178 ms after a delete of U21) runs on the `kelvin-connectivity` thread | smooth's table, rows "delete of U21", "undo", "rotate U21 twice" |
| Chunked tracks / track list cloned on delete | See measurements below | |
| `virtual-fill` 26 ms frame | Not seen in any jetson gesture trace; found in two older motion traces, see below | |

### `virtual-fill`

A frame whose cause (`quality.why` in a `--trace` file) is `virtual-fill` is a frame that Rune draws because an index-built list (`vendor/rune/src/runtime/virtual/window.rs`, `virtual_filling`) still mounts its overscan rows. Search of every trace on the MacBook (`~/kelvin-build/tmp-*/**/*.jsonl` and `~/kelvin-build/snap/motion/*.jsonl`, 73 + 10 files, 76,032 + 2,039 frames):

- smooth's eight jetson gestures (pan, zoom, drag, delete, undo, rotate, layer, route; `tmp-smooth/all-s11`): 0 frames with `virtual-fill`.
- `snap/motion/select.jsonl` (pic_programmer, 2026-12-03, MacBook debug build): 1 frame, 52.8 ms CPU, at the selection that fills the inspector list (`shell/right/inspector/inspector-face/inspector-list`, 13 property rows mounted in that frame).
- `snap/motion/tabs.jsonl`: 1 frame, 4.8 ms CPU, on the Nets tab of the layers panel (net rows mounted).
- The 26 ms frame of `progress.md` (Mac mini, release, 2026-12-03) has no trace file left on this machine.

Both are frames in which a list mounts rows for the first time. What the 52.8 ms is spent on (row build, text shaping, the fill itself) is not profiled. Not fixed in this lane: a fix belongs in Rune's fill (mount a bounded number of rows per frame) or in the inspector's row build, and it needs app builds on a machine above its disk floor to measure before and after (see Blockers met).

## Blockers met

- 2026-12-04 ~16:30: the Mac disk reached 3.3 to 3.8 GB free (floor 12 GB); this lane held 170 MB. A first `lane-cargo` build died with "No space left on device". Engine and CLI builds and tests moved to the PC (`pc-sh gaps`) until the floor is back.
