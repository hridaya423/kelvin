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

## Engine tests on macOS after these commits (`cargo test -p kelvin-engine --lib`, debug, 8 jobs)

- Stand-in install only (`KICAD_CLI` set, no stock data): 2733 passed, 37 failed. 30 of them need the stock `template` folder or the stock libraries (symbol place, design blocks, import, annotate, netlist, find, search).
- With `KICAD_STOCK_DATA_HOME=~/kelvin-build/stock/share/kicad` (the folder that the package was staged from; `~/kelvin-build/assemble-stock.sh` builds it): 2763 passed, 7 failed, 3 ignored. The 7: `drawing_sheet` (the stock drawing sheet is not in the folder), two `i18n` (no `internat` catalogues), `ltspice` (LTspice.app is installed here), `simulator` (the engine finds no ngspice from the test), `vcs::tests_remote` (a `.git` path is ssh on Unix, as in KiCad), `footprint_edit` (a read-only file does not stop a rename on Unix).
- Database tests on macOS: see the row. Environment: `KELVIN_ODBC_SQLITE_DRIVER=/opt/homebrew/lib/libsqlite3odbc.dylib`, `KELVIN_ODBC_POSTGRES=...` for a local PostgreSQL 16 (`--test-threads=1`: the four postgres cases share one database).
