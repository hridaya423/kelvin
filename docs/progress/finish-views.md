# Finish: views (Linux rows)

2026-11-24. Container image `kelvin-linux-build:1` (Debian 12, Rust 1.100.0, unixODBC, PostgreSQL, build packages of the app, Xvfb, Mesa Vulkan, ngspice). Dockerfile: `tools/docker-odbc/Dockerfile.linux`. Docker volumes `kelvin-linux-target`, `kelvin-linux-cargo` (build and crate caches), `kelvin-linux-kicad` (stock data copied from `kicad/kicad:10.0.8`). Docker needs a private config without a credential helper in a session 0 process: copy `docker.exe` to a folder, put only that folder on `PATH`, set `DOCKER_CONFIG` to a folder with `{}`.

## Linux results (the macOS halves stay with the other agent)
- `Database library: ODBC manager of Linux and macOS`: `database::` 22 passed, 0 failed (4 PostgreSQL QA cases through unixODBC and `psqlodbcw.so`, one new data source name test for `SQLConnectW`). Stays `partial`: macOS run.
- `Project archiver (zip of project files)`: the Unix `chmod` form now exists and passes as a user without root; `project::` 79 passed as root and as that user. Stays `done` with `unverified: macOS`.
- `Package of Kelvin`: Linux tar.gz built (237,301,848 bytes), checked by `package-check`, unpacked in clean Ubuntu 24.04, exports equal the Windows files (24 of 24 after masking dates), `kelvin-app --snap` runs with and without Xvfb. Stays `done` with `unverified: macOS bundle`.

## Open, with the reason
- Package, Linux: no Python runtime and no BOM script check (Windows only in `package-check`); `3dmodels`, `blocks`, `colors` not in the image; no input driven in the window (container run).
- SQL Server driver on Linux: Microsoft's `msodbcsql18` and its server image need a package source that is not in the allowed set.
