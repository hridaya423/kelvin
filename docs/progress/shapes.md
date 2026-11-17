# Stream: shapes (2D geometry kernel)

Branch: `t3/port-geometry-kernel`. Build dir: `D:/kelvin/target-shapes`.
Gate: `CARGO_TARGET_DIR=D:/kelvin/target-shapes cargo test -p kelvin-engine -j 4 geom`.
Memory rule after the 2026-11-17 crash: `-j 4`, one cargo process at a time, nothing large on drive C.

## Decisions

- `V2` (i32), `V2L` (i64), `V2D` (f64) are separate structs, not a generic `VECTOR2<T>`.
- Integer vector arithmetic wraps on overflow, as KiCad's `int` arithmetic does on its target compilers.
- `V2` keeps the derived lexicographic `Ord`, which equals KiCad's `std::less<VECTOR2I>`. KiCad's `VECTOR2::operator<` (squared length) is `V2::norm_less`.
- `V2 / f64` rounds with `KiROUND`, as KiCad's `VECTOR2I::operator/( double )` does. There is no integer division operator on `V2`.
- `llround` returns `i64::MIN` for NaN and out-of-range input, as x86-64 does.
- `rescale` for i64 uses i128, as KiCad's `__int128` path does.
- `BOX2D` is ported only as far as its tests and current callers need. `BOX2I` is complete.
- KiCad's reference build is MSVC. `geom/stl_sort.rs` ports MSVC's `std::sort` (introsort) so that the order of equal elements matches. Every KiCad `std::sort` call goes through it.
- SHAPE_LINE_CHAIN_BASE is the trait `LineChainBase` with default methods. Implementors: `ShapeLineChain`, `TriRef` (poly set triangle), later `ShapeSimple`.
- `int* aActual`, `VECTOR2I* aLocation` out-parameters become `Option<&mut i32>`, `Option<&mut V2>`.
- `GetCircleToPolyCorrection` has no global flag. KiCad sets the flag only in one plotter path.
- `SHAPE_LINE_CHAIN::Insert( vertex, arc )` shifts all shape indices, as KiCad's `aVertex == 0` path does. KiCad's loop for `aVertex > 0` is undefined behaviour.
- `GenerateBBoxCache` takes `&mut self` instead of using `mutable`. `SHAPE_POLY_SET::BuildBBoxCaches` also takes `&mut self`.
- The dead field `SHAPE_LINE_CHAIN::m_accuracy` and the dead `POINT_INSIDE_TRACKER::m_finished` are not ported.
- Line chain Clipper paths use `(i64, i64, i64)` tuples (x, y, z). Adapt when the Clipper2 branch merges.
- `SHAPE_POLY_SET` keeps the triangulation cache and the MMH3 checksum (`geom/mmh3_hash.rs`) as KiCad does. `TRI` is `Tri { a, b, c }` plus a borrowed view `TriRef`, not a parent pointer.
- Only the default fracture algorithm (`fractureSingleCacheFriendly`, `m_EnableCacheFriendlyFracture = true`) is ported.
- KiCad's `throw std::out_of_range` becomes `Err(VertexOutOfRange)`.
- `SHAPE_POLY_SET::RemoveNullSegments` on an empty set returns 0; KiCad dereferences an empty iterator there (undefined behaviour).
- Clipper-dependent poly set methods that ported code calls are present as `todo!()` stubs in `shape_poly_set/clipper_ops.rs`. They are the single place to fill when Clipper2 lands. Methods that nothing calls yet are not stubbed; they are listed below.
- The SHAPE hierarchy is `enum Shape` (owned) plus `enum ShapeRef<'a>` (borrowed, with an extra `Tri` variant for poly set triangles). Collision and nearest-point dispatch run on `ShapeRef`, in `shape_collisions.rs` and `shape_nearest_points.rs`. The C++ overload set becomes one named function per pair; `CollCaseReversed` becomes a call with swapped arguments plus MTV negation.
- `dynamic_cast<const SHAPE_LINE_CHAIN*>` on a `SHAPE_LINE_CHAIN_BASE` is `LineChainBase::as_line_chain()`.
- `SHAPE_POLY_SET::Collide( SHAPE* )` calls `CacheTriangulation` through a `const_cast`. The port keeps `&self`: when the cached triangulation is stale, it triangulates a clone and drops it afterwards. Results are the same; the cache is not refilled.
- `SHAPE::Collide( SHAPE* )` is virtual and only SHAPE_POLY_SET overrides it, so `ShapeRef::collide` sends a poly set receiver to `collide_shape` and everything else to `collideShapes`. The MTV form has no override.
- `wxASSERT( !aMTV )` becomes `debug_assert!`.
- `SHAPE_ARC::NearestPoints` overloads return `(pt_on_arc, pt_on_other, dist_sq)`; KiCad returns true in every path.
- `SHAPE_RECT( VECTOR2I, VECTOR2I )` takes two corners (`from_corners`), and a negative width stays negative, as in KiCad. `SHAPE_RECT( VECTOR2I, int, int )` is `from_pos_size`.
- `RoundRect::TransformToPolygon` replaces the buffer, as KiCad's `aBuffer = tmp` does.
- `SHAPE_LINE_CHAIN::GetWidth` is 0 (SHAPE default). `SHAPE_ARC::Format` is the SHAPE default, `"shape 7"`.

## Kept KiCad bugs

- `BOX2::SquaredDistance( VECTOR2 )` formula.
- `BOX2::Intersects( p1, p2 )` checks only three edges.
- The const and non-const `CIRCLE::Contains` differ (on-circle test against strict interior).
- `SHAPE_POLY_SET` vertex iterator over one outline that is not the last returns no vertices (`operator bool`).
- `GenerateHatchLines` overwrites the loop slope when it shortens a line.

## Done (compiles, gate below)

| KiCad source | Rust | KiCad test cases ported |
| --- | --- | --- |
| math/util.h | geom/util.rs | test_util.cpp: 1 case (48 rows) |
| math/vector2d.h | geom/vector2d.rs | test_vector2.cpp: 5 |
| math/box2.h | geom/box2.rs, box2_minmax.rs | test_box2.cpp: 10 |
| geometry/eda_angle | geom/eda_angle.rs | test_eda_angle.cpp: 2 |
| trigo.cpp | geom/trigo.rs | - |
| geometry/seg | geom/seg.rs | test_segment.cpp: 28 |
| geometry/circle | geom/circle.rs | test_circle.cpp: 7 |
| geometry/shape_arc | geom/shape_arc.rs | test_shape_arc.cpp: 17 (2 ignored, need Clipper) |
| geometry/shape_circle.h | geom/shape_circle.rs | - |
| geometry/shape_line_chain | geom/shape_line_chain/ | test_shape_line_chain.cpp: 36 (tests/test_shape_line_chain{,_shapes,_queries}.rs) |
| shape.h base | geom/shape.rs, shape_line_chain_base.rs | - |
| geometry/shape_poly_set (no Clipper) | geom/shape_poly_set/ | test_shape_poly_set.cpp: 3; test_shape_poly_set_iterator.cpp: 6; test_shape_poly_set_collision.cpp: 8; test_shape_poly_set_distance.cpp: 1 (7 rows) |
| geometry/arc_chord_params | geom/arc_chord_params.rs | test_arc_chord_params.cpp: 10 |
| geometry_utils | geom/geometry_utils.rs | - |
| convert_basic_shapes_to_polygon.cpp | geom/convert_basic_shapes_to_polygon.rs | - |
| mmh3_hash.h | geom/mmh3_hash.rs | - |
| shape_segment.h, shape_rect.h/.cpp, shape_simple.h, shape_compound.h/.cpp, shape.h `SHAPE_NULL` | geom/shape_segment.rs, shape_rect.rs, shape_simple.rs, shape_compound.rs, shape.rs | via collision tests |
| shape_collisions.cpp (every pair, compounds, MTV) | geom/shape_collisions.rs | test_shape_line_chain_collision.cpp: 5; test_shape_compound_collision.cpp: 1 |
| shape_nearest_points.cpp, `SHAPE_ARC::NearestPoints( SHAPE_RECT )` | geom/shape_nearest_points.rs | test_shape_nearest_points.cpp: 34 |
| direction45.h, line.h/.cpp, half_line.h/.cpp, point_types.h, roundrect.h/.cpp, shape_utils.h/.cpp | geom/direction45.rs, line.rs, half_line.rs, point_types.rs, roundrect.rs, shape_utils.rs | test_half_line.cpp: 3; test_roundrect.cpp: 5 (6 Rust tests) |
| test fixtures (fixtures_geometry.h, qa_utils construction helpers) | geom/tests/fixtures.rs | - |

Gate at commit c61d14a: 183 tests pass, 0 fail, 2 ignored.

## Clipper-dependent (deferred to the Clipper2 merge)

Stubbed with `todo!()` in `shape_poly_set/clipper_ops.rs`: `Simplify`, `BooleanIntersection`, `CacheTriangulation`.

Not ported because they need Clipper2: `BooleanAdd`, `BooleanSubtract`, `BooleanXor` (and the two-operand forms of all four booleans), `booleanOp`, `Inflate`, `Deflate`, `inflate2`, `inflateLine2`, `InflateWithLinkedHoles`, `OffsetLineChain`, `Unfracture` / `unfractureSingle` (ends in `Simplify`; its `unordered_set` walk order is pointer-hash dependent), `NormalizeAreaOutlines`, `BuildPolysetFromOrientedPaths`, `importTree`, `importPaths`, `importPolyPath`, `splitCollinearOutlines` (only caller is `Simplify`; it also needs KiCad's RTree visit order), `splitSelfTouchingOutlines` (only caller is `cacheTriangulation`; RTree order above 32 points), `partitionPolyIntoRegularCellGrid`, `SHAPE_LINE_CHAIN::OffsetLine`, `SHAPE_LINE_CHAIN( Clipper2Lib::Path64 )` import is ported against tuples.

Callers that reach the stubs at run time: `Fracture( true )`, `TransformOvalToPolygon` (so `SHAPE_SEGMENT` and degenerate `SHAPE_ARC` polygonization), `TransformRingToPolygon`, poly set `Rotate`/`Mirror`/`Scale` when a triangulation is cached, poly set collision against a general shape.

## Remaining

- 2026-11-17: Clipper2 is merged into `dev`. Scope grows: merge `dev`, fill the stubs, port every deferred Clipper-dependent method with its KiCad tests.
- Port tests: test_shape_rect_corner, test_kimath, test_vector_utils.
- Not portable before Clipper2: test_shape_poly_set_arcs.cpp (Simplify, booleans), test_shape_poly_set_split_outlines.cpp, test_poly_triangulation.cpp (CacheTriangulation).
- Port polygon_triangulation.h, vertex_set, convex_hull, corner_operations (with SHAPE_POLY_SET::chamferFilletPolygon), intersection, nearest, oval.
- Port vector3, matrix3x3, transform.cpp, bezier_curves.cpp.
- Seeded randomized cross-checks for collision and distance.
