# Finish: mac

Branch `mac/finish` on the user's MacBook Pro (macOS 27, arm64). Build directory `~/kelvin-build/target`; environment in `~/kelvin-build/env.sh`.

## Rows

- Database library: ODBC manager of Linux and macOS: the row stays `partial` (the Linux half runs on the PC). macOS result written into its note: 26 passed against unixODBC and 26 against iODBC.
- Project archiver: closed. Unix `chmod` test added and run on macOS; `unverified: ` text removed.
- Stock data without a KiCad install: closed. macOS bundle and run-from-build-folder branches ported; run from a `Kelvin.app` with an empty environment. `unverified: ` text removed.
- Package of Kelvin: macOS bundle built and run (`cargo xtask package`, `package-check`, `symbol_place`, headless app scene). The row keeps an `unverified: ` note: no Linux package, no 3D models, no stock `blocks`/`colors`/`internat`/`scripting`/`plugins` in the bundle, a debug build, window not opened on the user's screen.

## Left

- Database library: the run on Linux (the PC).
- Package: the Linux tar.gz; 3D models (kicad-packages3D, several GB); a release build; a window start (needs a desktop that is not the user's MacBook).
- iODBC: the Homebrew drivers are unixODBC builds; a Unicode driver that is built for iODBC would test the four-byte path with non-ASCII data.
