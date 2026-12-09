# g-rest3 gardening lane

Branch `t3/garden-workspace-deps-build-scripts` from `ba3133bca` (v02 after g-rest1 merged). Package: Prest-07 only, one commit: `garden Prest-07: workspace dependency versions and shared drop_pdb build helper`.

## Decisions

- `image`: all three users (app, engine, render) already set `default-features = false`, so the workspace entry carries it (`image = { version = "0.25", default-features = false }`) and each crate keeps only its own `features` list. No crate needs the default features added back.
- `windows-sys`: the crate's `default` feature is empty, so the workspace entry is the plain version and each crate keeps its own feature list. Feature union across the workspace is unchanged (proven by the tree diff below).
- `getrandom`, `libc`, `rayon`, `rustc-hash`, `prost`, `prost-types`, `miniz_oxide`: same version strings in `[workspace.dependencies]`; crates use `.workspace = true` in the same place (target tables for `libc`/`windows-sys` kept).
- Build scripts: `drop_the_pdb_of_debug_builds` was byte-identical in 8 files (md5 `1ab7e054254a25da9f61384b919fcbd9` for the function text in each). It now lives in `build/drop_pdb.rs` and each build script `include!`s it (`../../build/drop_pdb.rs` from `crates/*/build.rs`, `../build/drop_pdb.rs` from `xtask/build.rs`). Every existing `rerun-if` line is kept, and each `main` gains one `rerun-if-changed` for the included file so edits to it rerun the build script.
- `crates/app/Cargo.toml` `[[bin]]` entries untouched.

## Verify (PC, lane `g-rest3`; drive C free 49,729 MB at the after-run, floor 25 GB held)

- `cargo tree -e features --workspace`: 3,143 lines before and after; `diff` empty (0 bytes, rc 0).
- `git diff --exit-code Cargo.lock`: rc 0 before and after (also on the Mac). Byte-identical.
- `cargo check --workspace --all-targets`: PC Finished in 3m 28s; Mac through `~/kelvin-build/lane-cargo g-rest3` Finished in 1m 55s.
- PDB step: before, `cargo build --bin kelvin-app --bin kelvin` (6m 54s) left no `kelvin-app.pdb`/`kelvin.pdb` and 7 build-script outputs containing `cargo:rustc-link-arg=/DEBUG:NONE` (xtask is outside the two bins' graph). After, both bins relinked (05:50, were 05:41/05:42), still no `.pdb` for either bin, and 8 build-script outputs contain the line (xtask now included via `--all-targets`).
- Watcher: touching `build/drop_pdb.rs` on the Mac recompiled and reran the build scripts (`cargo check -p kelvin-cli -v` showed the `build_script_build` rustc lines and `Running .../build-script-build`).
- `cargo xtask comments` on PC: 0 forbidden in 0 files.
- Tests: none falls. The diff touches no test-bearing file (only `Cargo.toml` files, the 8 `build.rs` files, `build/drop_pdb.rs`, this file; every `build.rs` has 0 `#[test]`), and `cargo check --workspace --all-targets` compiled every test target on PC and Mac. No test was kept or strengthened, so there is no mutation line for this package.

Skipped: nothing in Prest-07. The half-written-cache and unwired-schema items are other packages (Prest-05, O1).
