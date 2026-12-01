# Mac install (stage 1)

Branch `mac/install` on the user's MacBook Pro (macOS 27, arm64), from `origin/dev` `dcfc81430` (2026-12-01).

## Facts at the start (2026-12-01)

- Free disk: 14 GB (`df -h /`: 460 GiB, 13 GiB used, 14 GiB avail). Above the 8 GB line, so no clean-up of Kelvin's folders.
- The clone: `~/kelvin` (the folder `~/.t3/projects/kicadrust` is only a stub with a README).
- Remotes: `origin` = `win-pc-ts:/c/Users/mukes/.t3/projects/kicadrust` (the PC's repository, over ssh with `~/.ssh/win-pc_ed25519`); `mini` = `mac-tailscale:kelvin.git` (the Mac mini). Route to the PC: `git fetch origin`, `git push origin mac/install`.
- Toolchain: rustc 1.99.1, cargo 1.99.1; `blaze` at `~/.cargo/bin/blaze`.
- `~/kelvin-build` exists (2.8 GB: stock 751 MB, libs 494 MB, packed-symbols 222 MB, an old package 1.1 GB, logs); `target` does not exist (deleted earlier).
- Stock folder `~/kelvin-build/stock/share/kicad` exists (`demos`, `footprints`, `schemas`, `symbols`, `template`); `~/kelvin-ref/kicad` exists.

## Stage 1 result (2026-12-01)

Disk: 14 GB free at the start, 11 GB at the end (`~/kelvin-build/target` 2.8 GB, scratch package 967 MB). Nothing of Kelvin's was deleted; no file of the user's was touched (`/Applications/KiCad` is read only: it is the source of `internat`, `plugins`, `scripting` in the package).

Route to the PC: `git fetch origin` and `git push origin mac/install` (`origin` = `win-pc-ts:/c/Users/mukes/.t3/projects/kicadrust`, ssh key `~/.ssh/win-pc_ed25519`). The folder `~/.t3/projects/kicadrust` is only a stub; the clone is `~/kelvin`.

Build (profile `perf`, `CARGO_TARGET_DIR=~/kelvin-build/target`, env of `~/kelvin-build/env.sh`):
- `blaze build` fails on this workspace (it cannot build the build script of `rustversion`); `cargo` is used.
- The registry sources in `~/.cargo/registry/src` had lost their `build/` and `target/` sub-folders (`cc`, `rustversion` failed to compile). Repair, run once: `cd ~/.cargo/registry/src/index.crates.io-*/ && for c in ../../cache/index.crates.io-*/*.crate; do tar xzkf "$c"; done` (keeps existing files, adds missing ones).
- Cold build of `kelvin-app` and `kelvin` (perf): 5 min 14 s (254 crates, 14 cores). After an edit of `crates/app` and `crates/cli`: 1 min 18 s. No macOS compile fault in the code of `dev` `dcfc81430`: no source change was needed to compile.
- Binaries: `kelvin` 61 MB, `kelvin-app` 112 MB. `kelvin-app` links `/opt/homebrew/opt/xz/lib/liblzma.5.dylib` (needs Homebrew xz).

Package: `cargo run -q --profile perf --bin xtask -- package <folder> --stock-from <share/kicad>` (xtask in the perf profile takes the perf binaries from `target/perf`; no change to `xtask` was needed for that). 31 s. `package-check` exits 0 (library lists, `sim_ngspice`, `sim_run`). `codesign --verify --deep --strict` valid. Size 967 MB without 3D models. The stock folder `~/kelvin-build/stock2/share/kicad` is symlinks: `symbols`, `footprints`, `template`, `schemas`, `demos` from `~/kelvin-build/stock` (10.0.8), `internat`, `plugins`, `scripting`, `3dmodels` from `/Applications/KiCad/KiCad.app/Contents/SharedSupport` (KiCad 10.0.7); `lib` -> `~/kelvin-build/stock/lib` (ngspice). Not in the package: `blocks`, `colors`, the Python runtime.

Headless pictures (from the packaged app, `env -i HOME=<scratch>`, Metal, `--scene <name> --size 1440x900 --scale 2 --at 2 --snap`): `--snap` with no `--at` captures the first frame, before the canvas upload: the canvas is empty (UI only). Use `--at 1` or later. Judged: board, schematic (`sheet-plain`), 3D view: text sharp, no missing glyphs, layout intact.

Input checks with `--script` events on the packaged app: Cmd+K opens the palette (`{"type":"key","name":"k","cmd":true}`; `{"physical":"cmd+k"}` does not reach the shortcut handler in a headless run); pinch (`magnify`) zooms 130 % to 292 %; a precise wheel without a modifier zoomed to 65 % before the change and pans after it; Cmd+wheel zooms.

Tests (`cargo test --profile perf -p kelvin-app --bin kelvin-app`, `KICAD_STOCK_DATA_HOME=stock2`, stand-in `kicad-install` with an `internat` link, an untracked symlink `crates/app/D:/kelvin/ref -> ~/kelvin-ref` because 29 tests open `D:/kelvin/ref/kicad/...` as a relative path on Unix): 1560 passed, 17 failed, 18 ignored (first run without the symlink: 1521 passed, 56 failed). The two Windows-known failures pass here. The 17 are Windows expectations or missing fixtures, none a fault of the app: hotkey labels `Alt+...` against `⌥+...` and the Mac default keys (`Cmd+R` for refresh, `R` for a key that is `Alt+F7` on Windows): `preferences::dialogs_extra_tests` 1, `preferences::eeschema_tests` 1, `shell::keymap::editor::tests` 4, `shell::kicad_action_tests` 1, `shell::view_action_tests` 1, `shell::tools::route::action_tests` 1; Windows paths: `shell::words` (`C:\work\...`), `shell::library_open` (`D:/kelvin/shell`); a data file as a PDF viewer program: `shell::datasheet` (permission denied); fixtures that live under `D:/kelvin/shell` or `D:/kelvin/oracle` on the PC: `sch_tools` 4, `simulator_tests` 1 (no ngspice found from the test).
