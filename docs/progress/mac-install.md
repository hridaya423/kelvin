# Mac install (stage 1)

Branch `mac/install` on the user's MacBook Pro (macOS 27, arm64), from `origin/dev` `dcfc81430` (2026-12-01).

## Facts at the start (2026-12-01)

- Free disk: 14 GB (`df -h /`: 460 GiB, 13 GiB used, 14 GiB avail). Above the 8 GB line, so no clean-up of Kelvin's folders.
- The clone: `~/kelvin` (the folder `~/.t3/projects/kicadrust` is only a stub with a README).
- Remotes: `origin` = `win-pc-ts:/c/Users/mukes/.t3/projects/kicadrust` (the PC's repository, over ssh with `~/.ssh/win-pc_ed25519`); `mini` = `mac-tailscale:kelvin.git` (the Mac mini). Route to the PC: `git fetch origin`, `git push origin mac/install`.
- Toolchain: rustc 1.99.1, cargo 1.99.1; `blaze` at `~/.cargo/bin/blaze`.
- `~/kelvin-build` exists (2.8 GB: stock 751 MB, libs 494 MB, packed-symbols 222 MB, an old package 1.1 GB, logs); `target` does not exist (deleted earlier).
- Stock folder `~/kelvin-build/stock/share/kicad` exists (`demos`, `footprints`, `schemas`, `symbols`, `template`); `~/kelvin-ref/kicad` exists.
