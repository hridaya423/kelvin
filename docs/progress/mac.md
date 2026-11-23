# Lane mac (the user's MacBook Pro, macOS 27, arm64)

Stopped on the user's order of 2026-11-23 20:21. Nothing runs on this Mac.

## Done

- `fa84a2b3b`: `crates/engine/src/database/odbc.rs`: the `odbccp32` `raw-dylib` test helper (`SQLConfigDataSourceW`, `create_database_file`) builds only with `cfg(all(test, windows))`. This was the only compile error: `cargo check --workspace --all-targets` passes on macOS after it (only warnings).
- `6484ae87e`: `crates/engine/src/action/hotkeys_basic.rs`: the two hotkey name tests (`key_names`, `config_file_round_trip`) expect `MODIFIER_CTRL` and `MODIFIER_ALT` (Cmd and Option on macOS, as the port yields) and not fixed "Ctrl" and "Alt". Windows output is unchanged.

## Measured (debug profile, 8 jobs, 14-core Mac)

- First full `cargo check --workspace --all-targets` (cold, includes fetching the git dependencies): 2 min 17 s, then 47 s after the fix.
- First `cargo test -p kelvin-engine --lib` build: about 2 min 45 s. The run: 238 to 284 s.
- Edit loop, a one-line change in the engine to a test result (`cargo test -p kelvin-engine --lib <filter>`): 17.2 s and 16.0 s.

## Engine tests on macOS (`cargo test -p kelvin-engine --lib`)

- With KICAD_CLI unset-equivalent (the Windows path of `.cargo/config.toml`): 2653 passed, 53 failed, 3 ignored.
- With a stand-in install (below) and the hotkey fix: 2671 passed, 35 failed, 3 ignored. Log: `~/kelvin-build/test2.log`.
- Causes of the 35 (none is a fault of the macOS port):
  - 25 tests in `core::design_block` (7), `sch_annotate` (4), `sch_place` (3), `sch_global_edit_tests` (3), `sch_import_tests` (2), `sch_find` (2), `sch_netlist_tests` (3), `sch_search`, `sch_table_cells_tests` (1 each): `symbol.place` refuses, "no symbol library is named Device/power". The stand-in install has `symbols/Device.kicad_sym` and `power.kicad_sym` (combined from the `kicad-symbols` 10.0.8 symdirs) but no `template/sym-lib-table`. Next step: copy `template/sym-lib-table` (and `fp-lib-table`) from a KiCad install into `~/kelvin-build/kicad-install/share/kicad/template`.
  - `i18n::tests` (2): need `share/kicad/internat` (.mo files); not available here.
  - `core::drawing_sheet` (1): needs the stock drawing sheets of an install.
  - `project::manager_tests` (2): NotFound of a file of an install (not read yet).
  - `sim::simulator` (1): no ngspice on this Mac.
  - `import::ltspice::the_library_folder_is_found_in_the_order_of_kicad` (1): LTspice.app is installed on this Mac, and the macOS branch of the port (as KiCad) finds it before the test's folders. The test is not hermetic on a Mac with LTspice.
  - `vcs::tests_remote::the_clone_command_...` (1): the test clones `/path/remote.git`; KiCad's `GetConnType` treats a name that ends in `.git` as ssh, and on Unix the URL becomes `ssh:///path/remote.git` (on Windows `C:/` contains a colon and stays a path). The port is as KiCad; the test assumes Windows paths.
  - `core::footprint_edit::a_save_to_a_read_only_footprint_file_...` (1): a read-only file does not stop a rename over it on Unix; the test assumes the Windows behaviour. Not changed, not weakened.
- Fixed by the stand-in install: 10 `remote_provider` tests and 7 `project::pcm_tests` (they needed `share/kicad/schemas`).

## Stand-in install and environment

- `~/kelvin-build/kicad-install/{bin/kicad-cli (empty file), share/kicad/schemas, share/kicad/symbols}`; the schemas are copied from `~/kelvin-ref/kicad/resources/schemas` and `kicad/pcm/schemas`.
- Cargo env on every command: `CARGO_TARGET_DIR=$HOME/kelvin-build/target KELVIN_REF=$HOME/kelvin-ref KELVIN_OFFLINE=1 TMPDIR=$HOME/kelvin-build/tmp KICAD_CLI=$HOME/kelvin-build/kicad-install/bin/kicad-cli`. `.cargo/config.toml` is not edited.
- `~/kelvin-build/run-tests.sh` runs the engine tests with `CARGO_INCREMENTAL=0`, stops the build below 3000 MB free, and empties `~/kelvin-build/tmp` at the end (the tests wrote 1.5 GB there).

## Disk

- Free at the end: 4.8 GB (3 GB floor ordered by the user). The disk was at 2.6 GB twice during the work: the incremental cache of the engine (about 1.2 GB) and the test scratch folder are the causes; both were deleted.
- Folders: `~/kelvin` 104 MB, `~/kelvin-ref` 1.3 GB (`kicad` at tag 10.0.8, shallow), `~/kelvin-build` 1.3 GB (target, the stand-in install, `libs/kicad-symbols` sparse clone, logs). `~/.cargo` holds 1.7 GB (registry and git), shared with the user's other work.

## Left

- The iODBC binding of the database library: not started. `odbc.rs` already loads `libodbc.2.dylib`, `libodbc.dylib` and the Homebrew paths at run time for macOS; the row asks for the iODBC names and headers (`docs/parity/*.md`: search "iODBC").
- The macOS package: not started (search "Package" in `docs/parity/*.md`).
- Next step: read those two rows, then the 25 symbol-library tests need the `template` folder.
- `cargo check` of the app on macOS passed (no platform error in `crates/app`, `render`, `cli`, `xtask`); the app was not run.
