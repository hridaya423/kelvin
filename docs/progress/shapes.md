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
- Clipper glue (after the `dev` merge at 070c0d3): `SHAPE_LINE_CHAIN` converts to and from `geom::clipper::Path64` with z values. The boolean Z callback is a closure that borrows the z-value buffer for the life of the `Clipper64`.
- Sort duplicate: `geom/stl_sort.rs` (this stream) and `geom/clipper/msvc_sort.rs` (clipper stream) both port MSVC `std::sort`. Shapes code uses `stl_sort` only. Merge the two in a later cleanup; the clipper file is not touched here.
- `thirdparty/rtree/geometry/rtree.h` is ported as `geom/rtree.rs` (Insert and Search only, 2-D, 8/4 nodes, spherical volume). The two KiCad configurations are `RTree<usize, i64>` (`intptr_t` volume: float half-extent truncated to integer, unit sphere volume 3) and `RTree<usize, i32>` (`double` volume, unit sphere volume `(double)3.141593f`).
- `unfractureSingle`: the edge set emulates MSVC `std::unordered_set` exactly (FNV-1a `std::hash<int>`, KiCad `hash_combine`, 8 initial buckets, max load factor 1, growth ×8 below 512 buckets, insert at bucket end, rehash keeps list order), because KiCad's edge hash is not symmetric under reversal and bridge detection depends on bucket collisions. The work queue (`unordered_set<EDGE_LIST_ENTRY*>`) walks in pointer-hash order in KiCad, which no port can reproduce; the port takes the lowest edge index first.
- `inflate2` / `inflateLine2`: KiCad calls `Clipper2Lib::SimplifyPaths` and discards its return value, so the call has no effect and is not ported. The thread-local `arc_tolerance_factor` cache does not change values and is not ported.
- `booleanOp`: the `newIntersectPoints` map is written and never read in KiCad; not ported. The `wxFAIL_MSG` for curved polygons is a no-op in release builds; not ported.
- `POLYGON_TRIANGULATION` / `VERTEX_SET` use an index arena (`Vec<Vertex>`). `VERTEX::split` keeps KiCad's orphan vertex push, so arena indices match. `insertTriVertex` ignores its `last` argument in KiCad, so subdivision vertices stay unlinked; kept. `TRIANGULATESIMPLIFICATIONLEVEL` = 50 and `TRIANGULATEMINIMUMAREA` = 1000 (ADVANCED_CFG defaults, non-MinGW). The vertex `userData` and `isEar( true )` path is not ported: nothing sets it. `cacheTriangulation`'s hint-data argument is not ported (public `CacheTriangulation` passes null); `TesselatePolygon`'s hint is ported because KiCad's tests set it.
- `SHAPE_POLY_SET::SquaredDistance( point, aOutlineOnly )` ignores `aOutlineOnly` in KiCad (it asserts false); the port matches.
- Collision quirk kept: for a circle whose centre is inside a `SHAPE_RECT`, KiCad reports `aActual` as the distance to the nearest edge minus the radius, not 0.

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
| geometry/shape_arc | geom/shape_arc.rs | test_shape_arc.cpp: 17 |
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
| shape_poly_set.cpp Clipper operations: booleanOp, BooleanAdd/Subtract/Intersection/Xor (one- and two-operand, `boolean_*_from`), inflate2, inflateLine2, Inflate, Deflate, OffsetLineChain, InflateWithLinkedHoles, importTree, importPolyPath, Simplify, NormalizeAreaOutlines, BuildPolysetFromOrientedPaths | geom/shape_poly_set/clipper_ops.rs | test_shape_poly_set_arcs.cpp: 3 |
| splitCollinearOutlines, isExteriorWaist, splitSelfTouchingOutlines | geom/shape_poly_set/split.rs | test_shape_poly_set_split_outlines.cpp: 2 |
| Unfracture, unfractureSingle | geom/shape_poly_set/unfracture.rs | - (no KiCad test) |
| cacheTriangulation, partitionPolyIntoRegularCellGrid | geom/shape_poly_set/triangulate.rs | test_poly_triangulation.cpp (below) |
| polygon_triangulation.h | geom/polygon_triangulation.rs | test_poly_triangulation.cpp: 20 |
| vertex_set.h/.cpp | geom/vertex_set.rs | via triangulation |
| thirdparty/rtree/geometry/rtree.h (Insert, Search) | geom/rtree.rs | via split-outline tests |
| corner_strategy.h | geom/corner_strategy.rs | - |
| SHAPE_LINE_CHAIN::OffsetLine, Clipper path import and export | geom/shape_poly_set/clipper_ops.rs, shape_line_chain/mod.rs | - (no KiCad test) |
| seeded randomized cross-checks (not a KiCad port) | geom/tests/test_random_cross_checks.rs | 2 tests × 4000 cases against an f64 brute-force reference; a circle-circle mutation fails it |

Gate at commit a04c5d6: 212 tests in `geom` pass, 0 fail, 0 ignored. The whole engine suite also passes.

## Clipper-dependent methods

All filled after the `dev` merge. No `todo!()` remains in `geom`. Not ported: `importPaths` (nothing calls it).

## Remaining

- Port tests: test_shape_rect_corner, test_kimath, test_vector_utils, test_vector3, test_matrix3x3, test_distribute, test_ellipse_to_bezier.
- Port corner_operations (test_chamfer, test_fillet, test_dogbone; with SHAPE_POLY_SET::chamferFilletPolygon, Chamfer, Fillet, ChamferPolygon, FilletPolygon), oval (test_oval), convex_hull, intersection, nearest.
- Port vector3, matrix3x3, transform.cpp, bezier_curves.cpp, ellipse, distribute.
