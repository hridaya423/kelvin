# router-world stream

Branch `t3/router-world-model`. Owns `crates/engine/src/router/`, `crates/engine/src/geom/shape_index*.rs`, the R-tree remove in `crates/engine/src/geom/rtree.rs`, the `pub mod router;` line in `crates/engine/src/lib.rs`, and this file.
Build: `CARGO_TARGET_DIR=D:/kelvin/target-router-world cargo test -p kelvin-engine -j 4`.

## Ownership design

KiCad's PNS model is a graph of raw pointers: items point to their owner node, lines point to their segments, joints point to items, and branch nodes point to items that the root owns. The port replaces every pointer with an id into one arena.

### The world

- `World<'r>` (in `pns_node`) owns everything: the item arena, the node arena, the root's garbage set, the rule resolver, the router interface, and the uid counter.
- Every KiCad `NODE` method is a `World` method that takes the node as a `NodeId`. `NodeId(0)` is the root. Node ids are never reused.
- `World` holds `rule_resolver: Option<&'r dyn RuleResolver>` and `iface: Option<&'r dyn RouterIface>`. KiCad keeps the resolver per node and copies it on `Branch`; every node in one world shares it here. The iface replaces the `ROUTER::GetInstance()->GetInterface()` singleton.

### Items

- The arena is `Vec<Option<Slot>>`. A slot holds the owner (`Option<NodeId>`) and either an `Item` or a hole marker that names its parent.
- `ItemId(u32)` indexes the arena. Ids increase monotonically and are never reused, so id order equals creation order.
- A via or a solid with a hole takes two consecutive ids: the item, then its hole. The hole data lives inside the parent struct (`Via::hole`, `Solid::hole`); the hole slot exists so that the R-tree and the obstacle sets can name the hole. A virtual via (`Via::vvia`) has no hole and no hole slot.
- The owner of a hole is the owner of its parent. KiCad flips the hole owner between the node and the parent item; every flip lands on the same answer as this rule.
- Removing an item from a node does not free its slot. The slot is freed when KiCad would `delete` the item: when the branch that owns it is released, or when the root releases its garbage.
- Items are plain structs: `Solid`, `Segment`, `Arc`, `Via`, `Line`, `Hole`, joined in `enum Item`. Shared fields live in `ItemBase`.
- `ItemRef<'a>` is a borrowed view of any item, stored or not: `id: Option<ItemId>` plus `ItemView`. Code that KiCad writes against `const ITEM*` takes an `ItemRef`.
- Linked items get a uid from `World` when they enter the arena with uid 0. KiCad draws a uid in every constructor; the values differ, the identity relation does not. `Arc::clone_item` resets the uid to 0, as `ARC::Clone` draws a fresh one.

### Lines and sets

- `Line` owns its `ShapeLineChain` and holds `links: Vec<ItemId>` (through `LinkHolder`).
- `Line::via: Option<Box<Via>>` plus `via_id: Option<ItemId>`. An owned via (`AppendVia`) has `via_id == None`. A linked via (`LinkVia`) keeps a copy of the stored via plus its id, and the id is in `links`. A copy of a line clones an owned via with `VIA::Clone` and copies a linked one, as the C++ copy constructor does.
- Methods that read or write linked items take the world: `line.marker(&world)`, `line.mark(&mut world, m)`, `line.rank(&world)`, `line.set_rank(&mut world, r)`.
- `Line::blocking_obstacle` is an `ItemKey`.
- `ItemSet` entries are `Stored(ItemId)` or `Owned(Box<Item>)`. `ITEM_SET::Add(const LINE&)` clones the line into an owned entry.
- `Joint` holds `links: Vec<ItemId>`.

### Nodes

- `NodeData`: joints, parent, children, overrides, max clearance, index, depth, edge exclusions.
- Joints: `BTreeMap<HashTag, Vec<Joint>>`. KiCad uses an `unordered_multimap`; within one tag the port keeps insertion order (the MSVC behaviour), across tags it orders by (x, y, net).
- Overrides: `BTreeSet<ItemId>`. Children: `BTreeSet<NodeId>`.
- The index (`pns_index`): one `ShapeIndex<ItemId>` per layer, a net map `BTreeMap<NetHandle, Vec<ItemId>>`, and `all_items: BTreeSet<ItemId>`.

### Collisions

- An obstacle names its two items with `ItemKey`: `Stored(ItemId)` for an item in the arena, or a role of the query head (`Head`, `HeadHole`, `HeadVia`, `HeadViaHole`). `World::resolve(key, head)` turns a key back into an `ItemRef`.
- `BTreeSet<Obstacle>` orders by (head key, item key), as KiCad's `std::set<OBSTACLE>` orders by the two pointers. Stored keys sort first, in creation order.
- `NearestObstacle` and `CheckColliding(LINE)` build one temporary segment per line segment on the stack. All of them share the `Head` key, as all of KiCad's temporaries share one stack address, so the set de-duplicates the same way. The line's own via is `HeadVia` (or its stored id when linked).

### Interfaces

- `RuleResolver` and `RouterIface` are traits with `&self` methods. An implementation that caches uses interior mutability. The test mocks are the first implementations; the board adapter comes later.
- The router singleton's corner mode is a parameter of `World::nearest_obstacle` and of the optimizer.
- `DebugDecorator` is a trait with no-op defaults. `NullDebugDecorator` and `RecordingDebugDecorator` implement it. Log calls are dropped.

### Topology and optimizer

- `Topology<'r> { node, iface }` replaces `TOPOLOGY( NODE*, ROUTER_IFACE* )`. Each method takes the world: `&World` to read, `&mut World` when KiCad adds to or branches the node.
- A `JOINT_SET` (`std::set<const JOINT*>`) is `BTreeMap<JointKey, Joint>`. The key is (tag, layer start, layer end). One node never holds two joints with the same key, because joints with the same tag have disjoint layer ranges, and a tag in a branch hides the same tag in the root.
- `NearestUnconnectedAnchorPoint` branches a temporary node and deletes it with `World::delete_node`, which ports the NODE destructor. The result is computed before the delete.
- `Optimizer::new(node, corner_mode)` replaces `OPTIMIZER( NODE* )`. The corner mode replaces `ROUTER::GetInstance()->Settings().GetCornerMode()` in `mergeStep` and `fanoutCleanup`. The static `OPTIMIZER::Optimize( LINE*, effort, NODE*, V )` is `Optimizer::optimize_line(line, effort, world, node, corner_mode, v)`.
- The `OPT_CONSTRAINT` classes are `enum OptConstraint`. `KEEP_TOPOLOGY_CONSTRAINT` stores the node it was created with, as the C++ does.

## Status

Done. The gate passes. Last commit before this file: "Correct two hand-derived router test expectations".

## Done

- geom: `shape_index.rs`, `shape_index_list.rs`, R-tree `remove` and `remove_all`.
- router: `pns_layerset`, `pns_item`, `pns_hole`, `pns_solid`, `pns_segment`, `pns_arc`, `pns_via`, `pns_linked_item`, `pns_link_holder`, `pns_utils`, `pns_debug_decorator`, `pns_line` (core, walkaround, drag), `pns_joint`, `pns_itemset`, `pns_index`, `pns_node` (mod, edit, query, assemble), `pns_router` (ROUTER_IFACE, modes), `pns_sizes_settings`, `pns_routing_settings`, `time_limit`, `pns_logger`, `pns_topology`, `pns_optimizer`.
- `pub mod router;` in `lib.rs`.
- Tests in `router/tests/`:
  - `mocks.rs`: `MockRuleResolver` (with the `NETCODE_RULE_RESOLVER` variant as `MockRuleResolver::netcode()`) and `MockIface` (`PNS_KICAD_IFACE_BASE::IsFlashedOnLayer` for items without a parent).
  - `pns_basics.rs`: 19 cases of `test_pns_basics.cpp`.
  - `walkaround_arcs.rs`: both cases of `router/test_pns_walkaround_arcs.cpp`.
  - `world.rs` (8), `optimizer.rs` (11), `topology.rs` (9): hand-derived. Each test name starts with the C++ class and function it checks.

## Gate numbers

`CARGO_TARGET_DIR=D:/kelvin/target-router-world cargo test -p kelvin-engine -j 4`, 2026-11-17:

- Library: 501 passed, 0 failed. Of these, 48 are router tests.
- Integration binaries: 12, 6 and 3 passed. Doc tests: 0.
- No warnings. `cargo check -p kelvin-engine -p xtask -j 4` is clean.

## Remaining (not ported, with the reason)

- `TOPOLOGY::AssembleTuningPath`, `walkTuningPath`, `findLinesFromVia`: they read `PCB_VIA`, `PAD` and `LENGTH_DELAY_CALCULATION` from the board. Port them with the board adapter.
- `TOPOLOGY::AssembleDiffPair` (both overloads): needs `DIFF_PAIR` (`pns_diff_pair`), which this stream does not own.
- `OPTIMIZER::Optimize( DIFF_PAIR* )`, `mergeDpSegments`, `mergeDpStep` and the free functions `findCoupledVertices`, `verifyDpBypass`, `coupledBypass`, `checkDpColliding`: need `DIFF_PAIR`.
- `Tighten`, `tightenSegment`, `shovedArea` (pns_optimizer.cpp): no header declares them and nothing calls them.
- The optimizer cache (`m_cache`, `m_cacheTags`, `cacheAdd`, `removeCachedSegments`, `CacheRemove`, `ClearCache`, `CACHE_VISITOR`): nothing calls `cacheAdd`, and no file calls `CacheRemove` or `ClearCache`. The cache is always empty.
- `ANGLE_CONSTRAINT_45`: nothing constructs it and its `Check` has no definition.
- Fields that KiCad stores and never reads: `m_collisionKindMask` (read only by the unused `CACHE_VISITOR`), the two `m_restrictedVertexRange` values, and `m_restrictAreaIsStrict` (`AREA_CONSTRAINT` ignores it). Callers drop `SetCollisionMask`. `set_restrict_area` takes only the area. `SetRestrictVertexRange` has no caller and is not ported; the `RESTRICT_VERTEX_RANGE` bit still adds its always-true constraint.
- `test_pns_basics.cpp` cases that need other streams: `PCBViaBackdrillCloneRetainsData` (`PCB_VIA`), `PNSInheritTrackWidthCursorProximity` (`PNS_KICAD_IFACE_BASE::inheritTrackWidth`), `PCBExprGeometryDependentFunctionDetection` (`PCBEXPR_COMPILER`), `PNSComponentDraggerBasicDrag` (`COMPONENT_DRAGGER`), `PNSDragArcRejectsNear180` (`DRAGGER`, `ROUTER`), `PNSMarkViolationsKeepsPadstackViaShape` (`ROUTER::StartRouting`).
- Other router QA files need the board or the placers: `test_meander_corner_radius.cpp` (`pns_meander`), `test_pns_diff_pair_tuning_width.cpp`, `test_pns_tuning_path_through_pad.cpp`, `test_tuning_pattern_layer.cpp` (all load a `BOARD`).
- Mock limits: `AddMockRule` has no caller, so the mock has no rule map. `isCopper` cannot see a `PAD` parent (the port has no board model), so it always returns true; no ported test gives an item a pad parent.

## Public API for the placer streams

All paths are under `crate::router`.

- `pns_node::World<'r>`: `new`, `set_rule_resolver`, `get_rule_resolver`, `set_iface`, `iface`, `gen_next_uid`; items: `item`, `try_item`, `item_mut`, `base_mut`, `owner`, `belongs_to`, `resolve`; node state: `node_exists`, `get_clearance`, `get_max_clearance`, `set_max_clearance`, `joint_count`, `depth`, `is_root`, `root`, `has_children`, `get_parent`, `overrides`, `get_overrides`, `index_items`, `index_size`, `get_updated_items`; lifecycle: `branch`, `commit(node, other)`, `kill_children`, `delete_node`.
- Edits (`pns_node/edit.rs`): `add_solid`, `add_via`, `add_segment`, `add_arc`, `add_raw`, `add_line`, `add_edge_exclusion`, `query_edge_exclusions`, `replace`, `replace_line`, `remove`, `remove_line`, `find_joint`, `find_joint_for`, `lock_joint`, `fixup_virtual_vias`.
- Queries (`pns_node/query.rs`): `query_colliding`, `nearest_obstacle(node, line, opts, corner_mode)`, `check_colliding_set`, `check_colliding`, `check_colliding_opts`, `hit_test`, `query_joints`, `all_items_in_net`, `clear_ranks`, `remove_by_marker`, `find_item_by_parent`, `find_items_by_parent`, `find_via_by_handle`.
- Lines (`pns_node/assemble.rs`): `assemble_line`, `assemble_line_ex`, `find_line_ends`, `find_lines_between_joints`.
- Types: `NodeId`, `Obstacle`, `CollisionSearchOptions`, `CollisionSearchContext`, `ItemFilter`, `Constraint`, `ConstraintType`, traits `RuleResolver` and `pns_router::RouterIface`; `pns_item::{Item, ItemId, ItemKey, ItemRef, ItemBase, BoardItemRef, NetHandle}` and the kind and marker constants.
- `pns_joint::Joint`: `is_line_corner`, `is_non_fanout_via`, `is_stitching_via`, `is_trivial_endpoint`, `is_trace_width_change`, `next_segment`, `via`, `pos`, `net`, `link_list`, `link_count`, `merge`, `overlaps`, `lock`, `is_locked`.
- `pns_itemset::{ItemSet, SetEntry}`: `add`, `add_owned`, `add_line`, `prepend`, `prepend_line`, the `filter_*` and `exclude_*` methods, `contains`, `erase`, `find_by_kind`, `find_vertex`, `count`, `size`, `get`.
- `pns_topology::Topology`: `simplify_line`, `connected_joints`, `nearest_unconnected_anchor_point`, `leading_rat_line`, `nearest_unconnected_item`, `assemble_trivial_path`, `connected_items`, `connected_items_from_joint`, `assemble_cluster`; `Cluster`, `JointSet`, `JointKey`, `joint_key`.
- `pns_optimizer`: `Optimizer::{new, optimize_line, optimize, set_world, set_effort_level, set_preserve_vertex, set_restrict_area}`, `CostEstimator`, `OptConstraint`, the effort constants.
- `pns_line::Line` (geometry, vias, walkaround, drag, link-aware marker and rank), `pns_sizes_settings::SizesSettings`, `pns_routing_settings::{RoutingSettings, new_routing_settings, PnsMode, PnsOptimizationEffort}`, `time_limit::TimeLimit`, `pns_logger::Logger`, `pns_debug_decorator::DebugDecorator`, `pns_utils` hull builders.

## Creation order instead of pointer order

KiCad iterates these containers in pointer or hash order. The port uses the order named.

| KiCad | Port |
| --- | --- |
| `std::set<OBSTACLE>` ordered by `m_head`, `m_item` pointers | `ItemKey` order: stored ids (creation order), then head roles |
| `NODE::m_override` (`unordered_set<ITEM*>`) in `Commit`, `GetUpdatedItems` | `ItemId` order |
| `INDEX::m_allItems` (`unordered_set<ITEM*>`) in `Commit`, `Branch`, `GetUpdatedItems`, `ClearRanks`, `RemoveByMarker`, `FindItemsByParent`, the node destructor | `ItemId` order |
| `NODE::AllItemsInNet` output (`std::set<ITEM*>`) | `ItemId` order |
| `NODE::m_children` (`std::set<NODE*>`) | `NodeId` order |
| `NODE::m_garbageItems` (`unordered_set<ITEM*>`) | `ItemId` order |
| `JOINT_MAP` iteration in `QueryJoints`, `FixupVirtualVias` | (x, y, net) order |
| `INDEX::m_netMap` (`std::map<NET_HANDLE, ...>`, pointer keys) | `NetHandle` value order |
| `TOPOLOGY::JOINT_SET` (`std::set<const JOINT*>`) in `ConnectedJoints`, `NearestUnconnectedItem` | (tag, layer start, layer end) order |
| `NearestUnconnectedItem` candidates (`std::set<ITEM*>`); equal distances go to the first | `ItemId` order |
| `followBranch` visited joints, `AssembleCluster` processed set | membership only, no order effect |

`followBranch` stops after 500 ms of wall-clock time (`ADVANCED_CFG::m_FollowBranchTimeout`), as KiCad does. A very large branch search can therefore give a different result on a slower machine.

## Kept KiCad bugs and quirks

- `SOLID` copy constructor sets `m_offset` to zero.
- `ARC::Clone` draws a new uid and copies only some flags.
- `VIA::Clone` does not copy `m_isFreePad`.
- `collideSimple` returns false (not the collisions found so far) when the layers do not overlap or a shape is missing, after the via and hole recursions have run.
- `LINE::ClipVertexRange` rotates only `[0, lastLink)` before it truncates, so with `firstLink > 0` the last kept link is the line's first link, not `lastLink`.
- `LINE::Walkaround` appends an outside vertex twice; the second append is a no-op because `Append` drops duplicates.
- `LINE::DragSegment` with free angle does nothing (KiCad asserts).
- `ITEM_SET::FilterMarker` ignores its invert flag.
- `JOINT::Merge` appends links without a duplicate check.
- `JOINT::NextSegment` does not call `IsLineCorner`, so `AssembleLine` with the default `aAllowSegmentSizeMismatch = true` continues across a width change.
- `NODE::QueryJoints` checks `Overrides( &joint )` on root joints; the override set holds items, never joints, so the check is always false. In a branch, a root joint that the branch has copied is returned twice.
- `NODE::FindJoint` in a branch falls back to the root only when the branch has no joint with that tag. A tag with no joint on the asked layer returns null.
- `NODE::HitTest` adds a multi-layer item once per layer index that finds it.
- `NODE::Remove` on a hole does nothing.
- `NODE::FixupVirtualVias` never increments its segment counter.
- The `corner_mode` setting is a `PARAM_ENUM` with min `ROUNDED_90` (3) and max `MITERED_45` (0). No value satisfies min <= value <= max, so a stored corner mode never loads.
- `OPTIMIZER::Optimize( line )` with no result line returns false and changes nothing. Two calls in the line placer do this.
- Each `Optimize` call appends its constraints to the optimizer, so a reused optimizer checks them again on the next call.
- `CORNER_COUNT_LIMIT_CONSTRAINT` and `RESTRICT_VERTEX_RANGE_CONSTRAINT` always pass. `AREA_CONSTRAINT` ignores its strict flag.
- `mergeColinear` steps past the segment after each removal.
- `smartPadsSingle` skips a vertex whose segment from the pad does not touch the pad (its comment says the opposite). It stores the best breakout length through `std::max<int>`.
- `circleBreakouts` truncates `radius * M_SQRT2` before it rotates, so a round pad of radius 0.5 mm gives orthogonal breakouts of 707106 nm and diagonal breakouts of 707105 nm. On a cost tie, an orthogonal exit wins.
- `rectBreakouts` on a square pad starts each diagonal breakout with a zero-length segment. Its direction is undefined, `CountCorners` counts the undefined angle, and every diagonal breakout of a square pad is rejected.

## Decisions

- The ADVANCED_CFG values that `LINE::DragArc` reads are constants at their KiCad defaults: `MaxTangentAngleDeviation` 1.0 degree, `MaxTrackLengthToKeep` 0.0005 mm.
- `LINE( VIA* )` keeps the via id when the caller passes one. Without an id, a copy of that line clones the via with `VIA::Clone`; KiCad shares the pointer.
- A linked via inside a `Line` is a copy. Marker and rank changes on the stored via do not reach the copy. Collision code reads only the via geometry, net and layers, which never change on a stored item.
- `LINE` ownership (`SetOwner` on lines) is not tracked; nothing in these files reads it.
- `BoardItemRef` carries the board item's `uuid: Kiid`, because the logger writes parent UUIDs.
- `RuleResolver::hull_cache` takes the iface, because a via hull asks the iface which layers it is flashed on.
- KiCad's `ITEM_SET` never frees the items it owns, so `followTrivialPath` can copy raw pointers out of a set that is about to die. The port clones the entries; the owned items drop with their set.
- The test mocks set the iface on the world, because KiCad's fixture installs the mock iface in the router singleton that the collision code reads.
