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
- Item 2: KiCad 10 already binds net classes to tuning profiles with a width per layer, turns them into implicit DRC width rules, and the ported `update_sizes_after_router_event` takes the new layer's width on a layer switch. Kelvin adds the missing step beside the port: one command writes the profiles from impedance targets (widths solved by KiCad's tuning profile calculator on the board's stackup) and binds the classes. A class with its own track width (diff pair width for a differential target), other than Default, keeps it and is reported as kept: the user's own width wins.

## Done

(in work)

## Remaining

(in work)

## Blockers met

- 2026-12-04 ~16:30: the Mac disk reached 3.3 to 3.8 GB free (floor 12 GB); this lane held 170 MB. A first `lane-cargo` build died with "No space left on device". Engine and CLI builds and tests moved to the PC (`pc-sh gaps`) until the floor is back.
