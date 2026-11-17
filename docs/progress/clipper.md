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
  - `rectclip.rs`, `rectclip/lines.rs`: clipper.rectclip.cpp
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
| 200,000 random, seed 1, plus corpus | 209,560 | 0 |
| 200,000 random, seed 2, plus corpus, after the file split | 209,560 | 0 |
| 20,000 random, seed 3, debug build (overflow checks on) | 20,000 | 0, no panic |

In total, 439,120 cases ran, with 0 mismatches. On seed 2, the total C++/Rust ratio is 1.04. Timings vary by about 30% between runs, because sibling streams load the machine.

The corpus is 19 boards from `D:/kelvin/ref/kicad/demos`, with 775 zones and 1,037 filled polygons. These give 9,560 cases.

Seed 1 per kind, release build, one thread. Times are for the clipping call only, without the encoding.

| Kind | Cases | Mismatches | Rust ms | C++ ms | C++/Rust |
| --- | --- | --- | --- | --- | --- |
| boolean | 89,963 | 0 | 10,502 | 10,323 | 0.98 |
| boolean_d | 10,048 | 0 | 811 | 840 | 1.04 |
| inflate_d | 6,145 | 0 | 622 | 485 | 0.78 |
| minkowski | 8,067 | 0 | 5,703 | 4,599 | 0.81 |
| offset | 59,941 | 0 | 140,095 | 96,631 | 0.69 |
| rectclip | 15,968 | 0 | 174 | 129 | 0.74 |
| simplify | 5,875 | 0 | 13 | 23 | 1.74 |
| sort | 3,993 | 0 | 35 | 34 | 0.96 |
| corpus_union | 2,211 | 0 | 37,796 | 115,172 | 3.05 |
| corpus_boolean | 2,157 | 0 | 45,500 | 139,392 | 3.06 |
| corpus_offset | 5,141 | 0 | 120,670 | 102,535 | 0.85 |
| corpus_board | 51 | 0 | 69,852 | 66,991 | 0.96 |
| total | 209,560 | 0 | 431,772 | 537,153 | 1.24 |

A C++/Rust value above 1 means that the Rust port is faster. The port is 0.7 to 1.0 times the C++ speed on random input and on offsets. It is about 3 times faster on the corpus unions and booleans. I did not profile the cause. A probable cause is that the C++ allocates each OutPt and OutRec on the heap, and the port keeps them in arenas.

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

- Nothing blocks the gate. Possible follow-ups:
  - Profile the offset path, where the port runs at 0.64 to 0.85 times the C++ speed.
  - Port the items under "Not ported" if a later KiCad port calls them.
  - Add a libstdc++ sort variant if Linux parity with KiCad becomes a requirement.
