# Speed item E7: the kernels of the zone fill and the small board load

Branch `speed/kernels` from `dev` `2ca3da894` (2026-11-30, about 13:50). Build directory `D:/kelvin/build/target-speed-fill` (profile `perf`), scratch `C:/kelvin-build/tmp-speed-fill`, run output `D:/kelvin/build/run-speed-fill/e7`. Binaries of the start commit: `run-speed-fill/e7/start`.

## State

In progress. Rows at the start (`xtask bench --job phase --runs 5`, 0 compilers beside, 15:05): pic_programmer board-load KiCad 70 ms, Kelvin 29.6 to 31.3 ms (ratio 0.41); kit-dev zone-fill KiCad 619 ms, Kelvin 299 ms (ratio 0.48).

## Tools (in `run-speed-fill/e7`, not committed)

- `env.sh`: the environment of `.cargo/config.toml` and `comp` (counts `cargo` and `rustc`).
- `cut.sh <xtask.exe> <board> <tag> [runs]`: one `bench --job phase` cut; `sb.py` prints the board-load and zone-fill rows with ms precision from the cut's JSON.
- `clip/shim`, `clip/oracle`: the Clipper oracle built against this worktree (`CARGO_TARGET_DIR=D:/kelvin/build/target-speed-fill/clipper-oracle-e7`, 7 s a build). `abclip.sh <dir> <pairs> <runs>` runs E6's start oracle (`clipper-oracle-base`) and this one in alternation on a folder of captured calls (E6's `e6/cap/kit`, `e6/cap/pic`).
- `geomshim`: a crate that holds only `crates/engine/src/geom` of this worktree (7 s a build). `tribench <board> [runs]` reads the largest fill of a board file, times `cache_triangulation(true, false)` and the zone-layer R-tree build of `ZoneLayer::new`, and prints a digest of the triangles and one of the R-tree (item order and 2,000 searches).
- `edit_*.py`: the temporary edits (stage timers, attempts) as scripts.

## Profiles

### pic_programmer board load (temporary timers, 3 compilers beside, 4 runs)

`DrcBoard::load` 29.6 to 31.3 ms: file read 0.4 to 0.5, parse 5.3 to 5.9; the join of the project parse (0.2) and the zone triangulation job 19.0 to 21.0 (triangulation of the 9,750-point outline 14.8 to 16.4: self-intersection test 0.3 to 0.4, `fracture(true)` 5.6 to 6.6, `split_self_touching_outlines` 1.7 to 1.9, partition 5.5 to 6.7, earcut of the cells 0.6 to 1.4; then the zone-layer R-tree 2.8 to 3.5); `DrcBoard::new` 3.9 to 4.4 (settings and footprint library table 1.0 to 1.4, connectivity 2.7 to 3.1).

### The Clipper sweep (largest kit-dev offset, `off-53188-50`, `rdtsc`, 4 compilers beside)

Sweep 81 to 100 M cycles: adjust walk 35 to 43 M (3.25 M edge visits, 98 active edges on average over 33,175 scanbeams, about 11 cycles a visit), the rest of the intersections 14 to 17 M, local-minimum insertion 15 to 18 M, top of scanbeam 9 to 12 M, scanline queue 5 M, horizontals 3 M; output build 2 to 3 M.

Over the 71 captured kit-dev calls: 8.3 % of the scanbeams have a crossing (14 % of the edge visits); 32 % have an adjacent pair closer than 0.5 nm at the top of the beam (edges that end at the same vertex).

## Tried and reverted

1. **Lazy `curr_x` with a check of adjacent pairs** (`e7/kinetic-attempt.patch`): each adjacent pair gets the first y at which it can cross (with a margin of 1 nm against rounding), kept in a heap; a scanbeam without a flagged pair that crosses skips the walk, and its ending edges come from the scanline queue in active-list order. Output equal on the 91 captured calls, but 46 % slower (kit-dev calls: 425 ms → 620 ms Rust, start 0.70 → 1.04 of the C++ time; 0 compilers beside): per scanbeam it made 10 pair computations and 6 heap pushes and pops in a heap of about 2,000 entries (stale pairs), more than the walk of about 55 to 100 edges that it saves.
2. **Reuse of the last scanbeam's sorted array when the active list did not change** (a flag set by every insert, delete and swap outside the crossing step): the array order equalled the list at every scanbeam of the whole oracle (109,560 cases, 0 mismatches, with a check at every scanbeam), but only 35 to 43 % of the walks were clean; 0.69 → 0.66 of the C++ time, within the noise of 2 to 4 compilers.
3. **A walk guided by the last array** (each step follows the array and checks the link; the list where they differ): 0.69 → 0.72 to 0.74 (4 to 5 compilers beside). No gain: the walk is bound by the load chain, and the check adds work.
4. **The adjust loop with local vectors and a slice of the edges** (no aliasing through `self`): no change beyond the noise.
