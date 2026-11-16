# Stream: shapes (2D geometry kernel)

Branch: `t3/port-geometry-kernel`. Build dir: `D:/kelvin/target-shapes`.
Gate: `CARGO_TARGET_DIR=D:/kelvin/target-shapes cargo test -p kelvin-engine geom`.

## Decisions

- `V2` (i32), `V2L` (i64), `V2D` (f64) are separate structs, not a generic `VECTOR2<T>`.
- Integer vector arithmetic wraps on overflow, as KiCad's `int` arithmetic does on its target compilers.
- `V2` keeps the derived lexicographic `Ord`, which equals KiCad's `std::less<VECTOR2I>`. KiCad's `VECTOR2::operator<` (squared length) is `V2::norm_less`.
- `V2 / f64` rounds with `KiROUND`, as KiCad's `VECTOR2I::operator/( double )` does. There is no integer division operator on `V2`.
- `llround` returns `i64::MIN` for NaN and out-of-range input, as x86-64 does.
- `rescale` for i64 uses i128, as KiCad's `__int128` path does.
- `BOX2D` is ported only as far as its tests and current callers need. `BOX2I` is complete.
- Tests of KiCad's own test files live in `crates/engine/src/geom/tests/`, one file per KiCad test file. Small KiCad test files sit inline in the ported module.

## Done

| KiCad source | Rust | KiCad test cases ported |
| --- | --- | --- |
| math/util.h | geom/util.rs | test_util.cpp: 1 case (48 rows) |
| math/vector2d.h | geom/vector2d.rs | test_vector2.cpp: 5 |
| math/box2.h | geom/box2.rs | test_box2.cpp: 10 |
| geometry/eda_angle | geom/eda_angle.rs | test_eda_angle.cpp: 2 |
| trigo.cpp | geom/trigo.rs | - |
| geometry/seg | geom/seg.rs | test_segment.cpp: 28 |

## Remaining

Everything else in the task list. See the task brief in the stream thread.
