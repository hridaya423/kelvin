# Stream: clipper

Branch `t3/port-clipper2-library`. Build directory `D:/kelvin/target-clipper`. Use `-j 4` and run one cargo process at a time.

Goal: a pure-Rust, bit-exact port of Clipper2 as KiCad 10.0.8 vendors it (`thirdparty/clipper2/Clipper2Lib`), in `crates/engine/src/geom/clipper/`.

## Done

- The port is in `crates/engine/src/geom/clipper/`:
  - `core.rs`: clipper.core.h
  - `engine.rs`, `ael.rs`, `scanbeam.rs`: clipper.engine.cpp, the sweep
  - `build.rs`: clipper.engine.cpp, output building, `ClipperD`, `execute` and `execute_tree`
  - `polytree.rs`: PolyTree64 and PolyTreeD, as an arena
  - `offset.rs`: clipper.offset.cpp
  - `rectclip.rs`: clipper.rectclip.cpp
  - `minkowski.rs`: clipper.minkowski.h
  - `stripe.rs`: KiCad's StripeIndex and the point-in-polygon helpers
  - `msvc_sort.rs`: MSVC STL `std::sort`
  - `mod.rs`: the clipper.h helpers
- The oracle is `tools/clipper-oracle`. It is a separate package outside the workspace. A `cc` build script compiles the vendored C++ with `USINGZ` plus `cpp/oracle.cpp`, a C ABI over flat i64 arrays. `src/wire.rs` encodes each case once and runs it through both sides. `src/random.rs` builds seeded random cases. `src/corpus.rs` builds cases from demo-board zones.
- Run it with:
  `cd tools/clipper-oracle && CARGO_TARGET_DIR=D:/kelvin/target-clipper cargo run --release --offline -j 4 -- --cases 200000 --seed 1`
  Options: `--no-corpus`, `--corpus DIR`, `--dump DIR` (mismatch inputs, default `D:/kelvin/tmp/clipper-mismatch`), and `--replay FILE`.
- Mutation check: with `ISORT_MAX` set to 16 instead of 32, 101 of 2,000 cases mismatch. The harness detects a real change.

## Gate numbers

| Run | Cases | Mismatches |
| --- | --- | --- |
| 2,000 random, seed 1 | 2,000 | 0 |
| 200,000 random, seed 1, plus corpus | running | |

## Decisions

- `USINGZ` is on, as in KiCad's CMakeLists. `Point64` carries z, and equality ignores z.
- The intersect list sort is a port of MSVC STL 14.51 `std::sort`, because MSVC is the oracle on this machine. KiCad on Linux sorts with libstdc++, and its order of equal elements can differ. Linux KiCad output can therefore differ from this port on ties. glibc libm can also differ from UCRT in the last bit of sin and cos.
- MSVC semantics are copied where KiCad's build depends on them: `nearbyint` is `_mm_cvtsd_si64` (round half to even, i64::MIN out of range), a double to int64 cast truncates with i64::MIN out of range, and `std::min` keeps its NaN behaviour.
- C++ exceptions (KiCad builds with exceptions) are `Result<_, ClipperError>` in `ClipperD`, scaling, and the precision checks.
- Pointer graphs are arenas with u32 indices.

## Not ported, and why

Nothing in KiCad calls these, and AGENTS.md forbids code that no file or test reaches:
- triangulation (KiCad does not build it)
- ReuseableDataContainer64
- the RectClip and Minkowski D variants
- TrimCollinear
- RamerDouglasPeucker
- StripeIndex::BuildFromPath
- the inclusive SegmentsIntersect
- the other clipper.h helpers

## Remaining

- Finish the 200,000-case gate and record its numbers.
- `rectclip.rs` is 1,037 lines. Split it below 1,000.
- `check_scale` in `core.rs` has needless `&mut` parameters.
